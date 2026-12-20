use super::landing_page::serve_landing_page;
use super::login_page::{
    clear_bearer_failures, handle_login, is_bearer_rate_limited, is_valid_gateway_key,
    record_bearer_failure, serve_login_page,
};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(crate) static ACTIVE_INFERENCE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
pub(crate) const MAX_CONCURRENT_INFERENCE: usize = 200;

/// RAII hold on one in-flight inference slot. Dropping it decrements the
/// counter, so a panic that unwinds through `next.run().await` (e.g. a handler
/// with no `catch_unwind`) can never permanently leak a slot. Streaming
/// handlers can also carry one into the stream so the slot is held until the
/// stream terminates, not released at handler return.
pub(crate) struct InferenceSlot;

impl InferenceSlot {
    /// Increments the counter and returns the guard plus the pre-increment
    /// count (so the caller can reject when already at the cap).
    pub(crate) fn acquire() -> (Self, usize) {
        let prev = ACTIVE_INFERENCE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        (InferenceSlot, prev)
    }
}

impl Drop for InferenceSlot {
    fn drop(&mut self) {
        ACTIVE_INFERENCE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

pub(crate) async fn connection_limiter(
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = request.uri().path();

    let is_inference = path.starts_with("/inference/v1/");
    if !is_inference {
        return next.run(request).await;
    }

    // RAII: the slot is released on drop, so it survives a panic-unwind through
    // next.run (an early return below drops it too, matching the old back-off).
    let (_slot, current) = InferenceSlot::acquire();
    if current >= MAX_CONCURRENT_INFERENCE {
        return axum::http::Response::builder()
            .status(429)
            .header("content-type", "application/json")
            .header("retry-after", "5")
            .body(axum::body::Body::from(
                r#"{"error":{"message":"Too many concurrent inference requests.","type":"rate_limit_error"}}"#,
            ))
            .unwrap();
    }

    next.run(request).await
}

/// Whether `serve` installs [`gateway_auth_gate`].
///
/// `GATEWAY_REQUIRE_AUTH` (`true` or `1`) alone decides. `GATEWAY_INSTANCE` is a
/// display label (the health SKU, the login page heading) and is never consulted
/// here: an earlier build skipped the gate whenever the instance was unset or
/// `demo`, which left a self-hoster who set `GATEWAY_REQUIRE_AUTH=true` without
/// `GATEWAY_INSTANCE` open on 0.0.0.0.
pub(crate) fn auth_gate_enabled() -> bool {
    std::env::var("GATEWAY_REQUIRE_AUTH")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false)
}

/// Opt-in public showcase mode (`GATEWAY_DEMO_MODE=true` or `1`).
///
/// Serves a static landing page at `/` with an "Enter App" CTA into `/inference`,
/// allows read-only catalog/session viewing and IP-rate-limited demo chat, while
/// keeping every wallet/staking mutation and sensitive admin route strictly gated
/// behind `GATEWAY_API_KEY`.
pub(crate) fn demo_mode_enabled() -> bool {
    std::env::var("GATEWAY_DEMO_MODE")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false)
}

fn demo_rpm_limit() -> usize {
    std::env::var("GATEWAY_DEMO_RPM")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(10)
}

fn demo_rate_limiter() -> &'static Mutex<HashMap<String, Vec<Instant>>> {
    static LIMITER: OnceLock<Mutex<HashMap<String, Vec<Instant>>>> = OnceLock::new();
    LIMITER.get_or_init(|| Mutex::new(HashMap::new()))
}

fn check_demo_rate_limit(client_ip: &str, max_per_minute: usize) -> bool {
    let now = Instant::now();
    let window = Duration::from_secs(60);
    let mut map = demo_rate_limiter()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let hits = map.entry(client_ip.to_string()).or_default();
    hits.retain(|t| now.duration_since(*t) < window);
    if hits.len() >= max_per_minute {
        return false;
    }
    hits.push(now);
    // Keep memory bounded under high unique-IP traffic
    if map.len() > 2048 {
        map.retain(|_, v| {
            v.retain(|t| now.duration_since(*t) < window);
            !v.is_empty()
        });
    }
    true
}

pub(super) fn extract_client_ip(headers: &axum::http::HeaderMap) -> String {
    if let Some(ip) = headers.get("fly-client-ip").and_then(|h| h.to_str().ok()) {
        let trimmed = ip.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|h| h.to_str().ok()) {
        if let Some(first) = xff.split(',').next() {
            let trimmed = first.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    "unknown".to_string()
}

/// Safe read-only admin GET endpoints needed by the public Demo UI to display
/// live models, staked lanes, and marketplace telemetry without exposing keys,
/// logs, setup, or write operations.
pub(crate) fn is_demo_safe_readonly_api(method: &axum::http::Method, path: &str) -> bool {
    if method != axum::http::Method::GET {
        return false;
    }
    matches!(
        path,
        "/admin/api/models"
            | "/admin/api/sessions"
            | "/admin/api/sessions/expired"
            | "/admin/api/marketplace"
            | "/admin/api/wallet"
            | "/admin/api/model-health"
            | "/admin/api/telemetry"
            | "/admin/api/usage"
            | "/admin/api/plan/status"
            | "/admin/api/templates"
            | "/inference/v1/models"
            | "/inference/api/models"
            | "/inference/api/sdk/status"
    ) || path.starts_with("/admin/api/model-health/")
        || path.starts_with("/admin/api/telemetry/")
}

pub(crate) async fn gateway_auth_gate(
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = request.uri().path();
    let method = request.method().clone();

    if path == "/inference/health" || path == "/inference/ping" || path.starts_with("/.fly/") {
        return next.run(request).await;
    }

    if let Ok(allowed) = std::env::var("ALLOWED_HOSTS") {
        if !allowed.is_empty() {
            let allowed_list: Vec<String> = allowed
                .split(',')
                .map(|s| s.trim().to_lowercase())
                .collect();
            let host = request
                .headers()
                .get("host")
                .and_then(|h| h.to_str().ok())
                .unwrap_or("")
                .split(':')
                .next()
                .unwrap_or("")
                .to_lowercase();
            // Do NOT trust an attacker-supplied `Host: localhost`: the Host
            // header is caller-controlled, so a loopback value must never
            // short-circuit the allowlist. Loopback access is granted by
            // binding (see run_normal_mode), not by the Host header; an
            // operator who wants localhost in the allowlist lists it there.
            if !host.is_empty() && !allowed_list.iter().any(|a| a == &host) {
                return axum::http::Response::builder()
                    .status(421)
                    .body(axum::body::Body::from(""))
                    .unwrap();
            }
        }
    }

    if path == "/auth/login" && method == axum::http::Method::GET {
        return serve_login_page(None);
    }
    if path == "/auth/login" && method == axum::http::Method::POST {
        return handle_login(request).await;
    }
    if path == "/welcome" && method == axum::http::Method::GET && demo_mode_enabled() {
        return serve_landing_page();
    }
    if path == "/auth/logout" {
        return axum::http::Response::builder()
            .status(302)
            .header("location", "/")
            .header(
                "set-cookie",
                "pistachio_session=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict",
            )
            .body(axum::body::Body::from(""))
            .unwrap();
    }

    if path == "/inference/api/sdk/status" {
        return next.run(request).await;
    }

    let auth_header = request
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let client_ip = extract_client_ip(request.headers());

    if let Some(bearer) = auth_header.strip_prefix("Bearer ") {
        if is_bearer_rate_limited(&client_ip) {
            return axum::http::Response::builder()
                .status(429)
                .header("content-type", "application/json")
                .header("retry-after", "60")
                .body(axum::body::Body::from(
                    r#"{"error":{"message":"Too many invalid API key attempts. Wait 60 seconds.","type":"rate_limit_error"}}"#,
                ))
                .unwrap();
        }
        if is_valid_gateway_key(bearer) {
            clear_bearer_failures(&client_ip);
            return next.run(request).await;
        }
        record_bearer_failure(&client_ip);
    }

    let cookies = request
        .headers()
        .get("cookie")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let session_key = cookies
        .split(';')
        .filter_map(|c| {
            let mut parts = c.trim().splitn(2, '=');
            let name = parts.next()?;
            let val = parts.next()?;
            if name == "pistachio_session" {
                Some(val.to_string())
            } else {
                None
            }
        })
        .next();

    if let Some(ref key) = session_key {
        if is_valid_gateway_key(key) {
            return next.run(request).await;
        }
    }

    // Static assets are GET-only; never match a suffix on an arbitrary method.
    // Note: checked AFTER admin/inference deny unless demo mode explicitly
    // permits specific read-only paths below.
    let is_static_asset = method == axum::http::Method::GET
        && !path.starts_with("/inference/v1/")
        && !path.starts_with("/admin/api/")
        && (path.starts_with("/assets/")
            || path.starts_with("/logos/")
            || path.ends_with(".js")
            || path.ends_with(".css")
            || path.ends_with(".png")
            || path.ends_with(".svg")
            || path.ends_with(".ico")
            || path.ends_with(".woff2"));

    if demo_mode_enabled() {
        if method == axum::http::Method::GET && path == "/" {
            return serve_landing_page();
        }
        if is_static_asset || is_demo_safe_readonly_api(&method, path) {
            return next.run(request).await;
        }
        // Public demo chat (OpenAI & Anthropic endpoints), rate-limited per IP.
        if method == axum::http::Method::POST
            && (path == "/inference/v1/chat/completions" || path == "/inference/v1/messages")
        {
            let client_ip = extract_client_ip(request.headers());
            if !check_demo_rate_limit(&client_ip, demo_rpm_limit()) {
                return axum::http::Response::builder()
                    .status(429)
                    .header("content-type", "application/json")
                    .header("retry-after", "60")
                    .body(axum::body::Body::from(
                        r#"{"error":{"message":"Demo rate limit reached. Wait a minute or self-host Pistachio with your own MOR wallet.","type":"rate_limit_error"}}"#,
                    ))
                    .unwrap();
            }
            return next.run(request).await;
        }
        // Allow read-only SPA routes under /inference/*
        if method == axum::http::Method::GET
            && (path == "/inference" || path.starts_with("/inference/"))
        {
            return next.run(request).await;
        }
        // Strictly block all admin API writes and sensitive admin reads in demo mode.
        if path.starts_with("/admin/api/") || path.starts_with("/inference/v1/") {
            return axum::http::Response::builder()
                .status(403)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(
                    r#"{"error":{"message":"Demo mode is read-only. Sign in with an admin key (/auth/login) or self-host Pistachio to stake and manage sessions.","type":"demo_read_only"}}"#,
                ))
                .unwrap();
        }
        // Redirect unauthenticated /admin UI navigations to the read-only /inference demo view.
        if method == axum::http::Method::GET && (path == "/admin" || path.starts_with("/admin/")) {
            return axum::http::Response::builder()
                .status(302)
                .header("location", "/inference")
                .body(axum::body::Body::from(""))
                .unwrap();
        }
    }

    // Deny the admin/inference plane BEFORE the static-asset allowlist. The
    // allowlist matches on path suffix only, so if it ran first a caller could
    // reach an unauthenticated admin route by suffixing a path parameter with
    // a static extension (e.g. DELETE /admin/api/keys/<id>.png). This middleware
    // is the only auth on the admin plane, so the deny must come first.
    if path.starts_with("/inference/v1/") || path.starts_with("/admin/api/") {
        return axum::http::Response::builder()
            .status(401)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                r#"{"error":{"message":"Invalid API key","type":"authentication_error"}}"#,
            ))
            .unwrap();
    }

    if is_static_asset {
        return next.run(request).await;
    }

    if auth_header.starts_with("Bearer ") {
        return axum::http::Response::builder()
            .status(401)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                r#"{"error":{"message":"Invalid API key","type":"authentication_error"}}"#,
            ))
            .unwrap();
    }

    serve_login_page(None)
}

#[cfg(test)]
mod tests {
    use super::{auth_gate_enabled, check_demo_rate_limit, is_demo_safe_readonly_api};
    use axum::http::Method;

    /// One test owns both variables: parallel tests sharing process env would race.
    #[test]
    fn require_auth_alone_installs_the_gate() {
        let saved_auth = std::env::var("GATEWAY_REQUIRE_AUTH").ok();
        let saved_instance = std::env::var("GATEWAY_INSTANCE").ok();

        std::env::set_var("GATEWAY_REQUIRE_AUTH", "true");
        std::env::remove_var("GATEWAY_INSTANCE");
        assert!(
            auth_gate_enabled(),
            "unset GATEWAY_INSTANCE must not skip the gate"
        );
        std::env::set_var("GATEWAY_INSTANCE", "");
        assert!(
            auth_gate_enabled(),
            "empty GATEWAY_INSTANCE must not skip the gate"
        );
        std::env::set_var("GATEWAY_INSTANCE", "demo");
        assert!(
            auth_gate_enabled(),
            "GATEWAY_INSTANCE=demo must not skip the gate"
        );
        std::env::set_var("GATEWAY_INSTANCE", "prod");
        assert!(auth_gate_enabled());

        std::env::set_var("GATEWAY_REQUIRE_AUTH", "1");
        assert!(auth_gate_enabled());
        std::env::set_var("GATEWAY_REQUIRE_AUTH", "false");
        assert!(!auth_gate_enabled());
        std::env::remove_var("GATEWAY_REQUIRE_AUTH");
        assert!(
            !auth_gate_enabled(),
            "no GATEWAY_REQUIRE_AUTH means local mode"
        );

        match saved_auth {
            Some(v) => std::env::set_var("GATEWAY_REQUIRE_AUTH", v),
            None => std::env::remove_var("GATEWAY_REQUIRE_AUTH"),
        }
        match saved_instance {
            Some(v) => std::env::set_var("GATEWAY_INSTANCE", v),
            None => std::env::remove_var("GATEWAY_INSTANCE"),
        }
    }

    #[test]
    fn demo_readonly_allowlist_blocks_mutations_and_sensitive_reads() {
        // Safe public catalog & status GETs allowed
        assert!(is_demo_safe_readonly_api(&Method::GET, "/admin/api/models"));
        assert!(is_demo_safe_readonly_api(
            &Method::GET,
            "/admin/api/sessions"
        ));
        assert!(is_demo_safe_readonly_api(
            &Method::GET,
            "/admin/api/marketplace"
        ));
        assert!(is_demo_safe_readonly_api(
            &Method::GET,
            "/inference/v1/models"
        ));

        // ALL mutations strictly blocked
        assert!(!is_demo_safe_readonly_api(
            &Method::POST,
            "/admin/api/sessions"
        ));
        assert!(!is_demo_safe_readonly_api(
            &Method::DELETE,
            "/admin/api/sessions/0x123"
        ));
        assert!(!is_demo_safe_readonly_api(
            &Method::POST,
            "/admin/api/plan/start"
        ));
        assert!(!is_demo_safe_readonly_api(
            &Method::POST,
            "/admin/api/wallet/send"
        ));

        // Sensitive admin GETs strictly blocked
        assert!(!is_demo_safe_readonly_api(&Method::GET, "/admin/api/keys"));
        assert!(!is_demo_safe_readonly_api(
            &Method::GET,
            "/admin/api/settings"
        ));
        assert!(!is_demo_safe_readonly_api(&Method::GET, "/admin/api/logs"));
        assert!(!is_demo_safe_readonly_api(
            &Method::GET,
            "/admin/api/setup/status"
        ));
    }

    #[test]
    fn demo_rate_limiter_enforces_per_ip_rpm() {
        let ip = "203.0.113.99";
        assert!(check_demo_rate_limit(ip, 2));
        assert!(check_demo_rate_limit(ip, 2));
        assert!(
            !check_demo_rate_limit(ip, 2),
            "3rd request within 60s must be blocked"
        );
        // Separate IP unaffected
        assert!(check_demo_rate_limit("203.0.113.100", 2));
    }

    /// Full HTTP middleware round-trip for `GATEWAY_DEMO_MODE=true` using
    /// `tower::ServiceExt::oneshot` (no TCP sockets needed, runs in CI and sandbox).
    #[tokio::test]
    async fn demo_mode_middleware_end_to_end() {
        use axum::body::{to_bytes, Body};
        use axum::http::{Request, StatusCode};
        use axum::routing::{get, post};
        use axum::Router;
        use tower::ServiceExt;

        let saved_demo = std::env::var("GATEWAY_DEMO_MODE").ok();
        let saved_rpm = std::env::var("GATEWAY_DEMO_RPM").ok();
        let saved_key = std::env::var("GATEWAY_API_KEY").ok();

        std::env::set_var("GATEWAY_DEMO_MODE", "true");
        std::env::set_var("GATEWAY_DEMO_RPM", "2");
        std::env::set_var("GATEWAY_API_KEY", "pst_test_admin_secret_123456");

        let app = Router::new()
            .route("/inference", get(|| async { "SPA_INFERENCE" }))
            .route(
                "/inference/v1/chat/completions",
                post(|| async { "CHAT_OK" }),
            )
            .route("/admin/api/models", get(|| async { "MODELS_OK" }))
            .route("/admin/api/sessions", post(|| async { "SESSION_CREATED" }))
            .route("/admin/api/keys", get(|| async { "KEYS_SECRET" }))
            .route("/admin", get(|| async { "ADMIN_UI" }))
            .layer(axum::middleware::from_fn(super::gateway_auth_gate));

        // 1. GET / serves static landing page with "Enter App" -> /inference
        let resp = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = to_bytes(resp.into_body(), 65536).await.unwrap();
        let html = String::from_utf8_lossy(&body);
        assert!(
            html.contains("Enter App"),
            "landing page must show Enter App CTA"
        );
        assert!(
            html.contains("href=\"/inference\""),
            "Enter App must link to /inference"
        );

        // 2. GET /inference passes through to the SPA (which plays Morpheus splash)
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/inference")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 3. Read-only GET /admin/api/models passes through
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/api/models")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 4. Mutating POST /admin/api/sessions is strictly blocked (403 demo_read_only)
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/api/sessions")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        let body = to_bytes(resp.into_body(), 4096).await.unwrap();
        assert!(String::from_utf8_lossy(&body).contains("demo_read_only"));

        // 5. Sensitive GET /admin/api/keys is strictly blocked (403)
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/api/keys")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        // 6. Unauthenticated GET /admin redirects 302 -> /inference
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FOUND);
        assert_eq!(resp.headers().get("location").unwrap(), "/inference");

        // 7. Public demo chat allows 2 req/min per IP and rate-limits the 3rd with 429
        for attempt in 1..=3 {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/inference/v1/chat/completions")
                        .header("fly-client-ip", "198.51.100.42")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            if attempt <= 2 {
                assert_eq!(resp.status(), StatusCode::OK);
            } else {
                assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
            }
        }

        // 8. Admin Bearer key bypasses demo read-only and unlocks POST /admin/api/sessions
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/api/sessions")
                    .header("authorization", "Bearer pst_test_admin_secret_123456")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        match saved_demo {
            Some(v) => std::env::set_var("GATEWAY_DEMO_MODE", v),
            None => std::env::remove_var("GATEWAY_DEMO_MODE"),
        }
        match saved_rpm {
            Some(v) => std::env::set_var("GATEWAY_DEMO_RPM", v),
            None => std::env::remove_var("GATEWAY_DEMO_RPM"),
        }
        match saved_key {
            Some(v) => std::env::set_var("GATEWAY_API_KEY", v),
            None => std::env::remove_var("GATEWAY_API_KEY"),
        }
    }
}
