//! The admin write guard: refuses a cross-site write to the doors that move
//! the wallet.
//!
//! The server listens on localhost, and any web page the person visits can
//! send a form or `fetch` POST there. These doors refuse such a request:
//!
//! - `POST /admin/api/setup/private-key` and `/admin/api/setup/clear-wallet`;
//! - every write to `/admin/api/sessions` and `/admin/api/sessions/*`, and
//!   `POST /admin/api/operations/reclaim` (they open or close sessions);
//! - `POST /admin/api/wallet/withdraw-stakes`;
//! - every write to `/admin/api/plan` and `/admin/api/plan/*`, and
//!   `POST /admin/api/templates/:id/activate` (it starts the plan loop too).
//!
//! A guarded write passes only when both hold:
//!
//! 1. It does not come from another site. A browser-sent `Origin` must be this
//!    server's own origin, and a browser-sent `Sec-Fetch-Site` must be
//!    `same-origin` or `none`. A script (curl, the plan loop) sends neither.
//! 2. It carries the token. `X-Pistachio-CSRF` must equal this process's token
//!    (`crate::csrf_token`), compared in constant time. A request with a valid
//!    gateway key in `Authorization: Bearer` needs no token: a browser never
//!    adds that header on its own, so it is not ambient authority. A session
//!    cookie is ambient, so a cookie request needs the token.
//!
//! The dashboard reads the token from `GET /admin/api/csrf`. That door makes
//! the same origin check and sends no CORS header, so a page on another site
//! cannot read the token.

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};

use crate::csrf_token;

/// The door that hands the dashboard its token.
pub const TOKEN_PATH: &str = "/admin/api/csrf";

/// The Vite dev server (`npm run dev` in `ui/`) proxies the admin API, so its
/// origin is the dashboard's origin during UI development. The CORS allow-list
/// in `bootstrap::build_cors` names it too.
const DEV_UI_ORIGIN: &str = "http://localhost:3031";

/// What the guard needs to know about the server it runs in.
#[derive(Clone, Copy, Debug)]
pub struct CsrfConfig {
    /// The port the server listens on. The loopback origins on this port are
    /// the dashboard's own origin.
    pub port: u16,
    /// Gateway mode (`GATEWAY_REQUIRE_AUTH` on). The dashboard may then be
    /// served under any host name, so an `Origin` that names the request's own
    /// `Host` is the server's origin. In local mode only the loopback origins
    /// are, which refuses a DNS-rebinding page.
    pub gateway: bool,
}

/// Add the token door and the guard to a finished router. Every server mode
/// (normal, setup, error) calls this on its whole app.
pub fn apply(router: Router, config: CsrfConfig) -> Router {
    router
        .route(TOKEN_PATH, get(token_door))
        .layer(axum::middleware::from_fn_with_state(config, guard))
}

/// Whether `method` on `path` is one of the guarded writes.
pub fn is_guarded(method: &Method, path: &str) -> bool {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return false;
    }
    path == "/admin/api/setup/private-key"
        || path == "/admin/api/setup/clear-wallet"
        || under(path, "/admin/api/sessions")
        || path == "/admin/api/operations/reclaim"
        || path == "/admin/api/wallet/withdraw-stakes"
        || under(path, "/admin/api/plan")
        || (path.starts_with("/admin/api/templates/") && path.ends_with("/activate"))
}

fn under(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

async fn guard(State(config): State<CsrfConfig>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let is_door = path == TOKEN_PATH && request.method() == Method::GET;
    if !is_door && !is_guarded(request.method(), path) {
        return next.run(request).await;
    }
    if let Some(refusal) = cross_site_refusal(&config, request.headers()) {
        return refusal;
    }
    if is_door || has_valid_bearer(request.headers()) {
        return next.run(request).await;
    }
    match request
        .headers()
        .get(csrf_token::HEADER)
        .and_then(|v| v.to_str().ok())
    {
        Some(candidate) if csrf_token::matches(candidate) => next.run(request).await,
        Some(_) => refuse(
            "csrf_token_invalid",
            "The X-Pistachio-CSRF header does not match this server's token. The token changes each time Pistachio starts. Read it again from GET /admin/api/csrf.",
        ),
        None => refuse(
            "csrf_token_missing",
            "This admin request needs the X-Pistachio-CSRF header. Read the token from GET /admin/api/csrf and send it in that header.",
        ),
    }
}

/// A refusal when the browser says the request comes from another site.
fn cross_site_refusal(config: &CsrfConfig, headers: &HeaderMap) -> Option<Response> {
    if let Some(site) = headers.get("sec-fetch-site") {
        let site = site.to_str().unwrap_or("");
        if site != "same-origin" && site != "none" {
            return Some(refuse(
                "cross_site_refused",
                "Pistachio refuses this admin request because it comes from another site. Use the Pistachio dashboard.",
            ));
        }
    }
    if let Some(origin) = headers.get(header::ORIGIN) {
        let origin = origin.to_str().unwrap_or("").to_ascii_lowercase();
        let host = headers
            .get(header::HOST)
            .and_then(|h| h.to_str().ok())
            .map(|h| h.to_ascii_lowercase());
        if !origin_is_own(config, &origin, host.as_deref()) {
            return Some(refuse(
                "cross_origin_refused",
                "Pistachio refuses this admin request because its Origin is not the Pistachio dashboard.",
            ));
        }
    }
    None
}

fn origin_is_own(config: &CsrfConfig, origin: &str, host: Option<&str>) -> bool {
    let port = config.port;
    let loopback = [
        format!("http://localhost:{port}"),
        format!("http://127.0.0.1:{port}"),
        format!("http://[::1]:{port}"),
    ];
    if loopback.iter().any(|o| o == origin) || origin == DEV_UI_ORIGIN {
        return true;
    }
    match host {
        Some(host) if config.gateway && !host.is_empty() => {
            origin == format!("https://{host}") || origin == format!("http://{host}")
        }
        _ => false,
    }
}

fn has_valid_bearer(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|key| !key.is_empty() && super::login_page::is_valid_gateway_key(key))
}

fn refuse(code: &str, message: &str) -> Response {
    tracing::warn!(code, "admin write guard refused a request");
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "error": { "message": message, "type": "csrf_error", "code": code }
        })),
    )
        .into_response()
}

/// `GET /admin/api/csrf`. The guard has already refused another site.
async fn token_door() -> Response {
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Json(serde_json::json!({
            "token": csrf_token::token(),
            "header": "X-Pistachio-CSRF",
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarded_writes_and_unguarded_reads() {
        let post = Method::POST;
        let delete = Method::DELETE;
        for path in [
            "/admin/api/setup/private-key",
            "/admin/api/setup/clear-wallet",
            "/admin/api/sessions",
            "/admin/api/sessions/batch",
            "/admin/api/sessions/refresh",
            "/admin/api/sessions/close-expired",
            "/admin/api/operations/reclaim",
            "/admin/api/wallet/withdraw-stakes",
            "/admin/api/plan",
            "/admin/api/plan/start",
            "/admin/api/plan/stop",
            "/admin/api/templates/starter/activate",
        ] {
            assert!(is_guarded(&post, path), "POST {path} must be guarded");
        }
        assert!(is_guarded(&delete, "/admin/api/sessions/0xabc"));
        assert!(is_guarded(&Method::PUT, "/admin/api/plan"));

        assert!(!is_guarded(&Method::GET, "/admin/api/sessions"));
        assert!(!is_guarded(&Method::OPTIONS, "/admin/api/plan/start"));
        assert!(!is_guarded(
            &Method::HEAD,
            "/admin/api/wallet/withdraw-stakes"
        ));
        assert!(!is_guarded(&post, "/admin/api/sessionsx"));
        assert!(!is_guarded(&post, "/admin/api/planner"));
        assert!(!is_guarded(&post, "/admin/api/setup/reload"));
        assert!(!is_guarded(&post, "/inference/v1/chat/completions"));
        assert!(!is_guarded(&post, "/inference/v1/sessions/claim"));
        assert!(!is_guarded(&post, "/admin/api/templates"));
    }

    #[test]
    fn own_origin_is_loopback_on_the_port_or_the_host_in_gateway_mode() {
        let local = CsrfConfig {
            port: 19377,
            gateway: false,
        };
        assert!(origin_is_own(&local, "http://localhost:19377", None));
        assert!(origin_is_own(&local, "http://127.0.0.1:19377", None));
        assert!(origin_is_own(&local, "http://[::1]:19377", None));
        assert!(origin_is_own(&local, DEV_UI_ORIGIN, None));
        assert!(!origin_is_own(&local, "http://localhost:8080", None));
        assert!(!origin_is_own(&local, "null", None));
        // DNS rebinding: the page and the Host agree, but they are not loopback.
        assert!(!origin_is_own(
            &local,
            "http://rebind.example:19377",
            Some("rebind.example:19377")
        ));

        let gateway = CsrfConfig {
            port: 19377,
            gateway: true,
        };
        assert!(origin_is_own(
            &gateway,
            "https://gw.example.com",
            Some("gw.example.com")
        ));
        assert!(!origin_is_own(
            &gateway,
            "https://evil.example",
            Some("gw.example.com")
        ));
        assert!(!origin_is_own(&gateway, "https://evil.example", None));
    }
}
