//! The admin write guard (CSRF) on the doors that move the wallet.
//!
//! The server listens on localhost, and any page the person visits can POST
//! there. Each guarded door must refuse (403) a write with no token, a wrong
//! token, a foreign `Origin` or a cross-site `Sec-Fetch-Site`, and must pass
//! the dashboard's own write (right token, own origin).
//!
//! The setup-mode and error-mode routers run their production handlers
//! (`set_private_key`, `clear_wallet`). The normal-mode doors need a live chain
//! client, so stub handlers stand at the same method and path, behind the same
//! `csrf::apply` that `serve` puts on the normal-mode app.
//!
//! Every test runs with HOME in a temp dir: `clear_wallet` deletes
//! `$HOME/.pistachio/config.toml`.

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::routing::{delete, get, post};
use axum::Router;
use pistachio::serve::csrf::{self, CsrfConfig};
use pistachio::serve::{error_mode_router, setup_mode_router, ErrorModeStatus};
use std::sync::OnceLock;
use tower::ServiceExt;

const PORT: u16 = 19377;
const OWN: &str = "http://localhost:19377";
const EVIL: &str = "https://evil.example";
const BAD_KEY_BODY: &str = r#"{"key":"0xnot-a-key"}"#;

fn test_home() -> &'static std::path::Path {
    static HOME: OnceLock<tempfile::TempDir> = OnceLock::new();
    HOME.get_or_init(|| {
        let dir = tempfile::tempdir().expect("tempdir");
        std::env::set_var("HOME", dir.path());
        dir
    })
    .path()
}

fn token() -> String {
    pistachio::csrf_token::token().to_string()
}

#[derive(Default, Clone)]
struct Call {
    origin: Option<&'static str>,
    site: Option<&'static str>,
    token: Option<String>,
    bearer: Option<String>,
    cookie: Option<String>,
    host: Option<&'static str>,
}

impl Call {
    /// What the dashboard sends: its own origin, same-origin, the token.
    fn dashboard() -> Self {
        Call {
            origin: Some(OWN),
            site: Some("same-origin"),
            token: Some(token()),
            ..Default::default()
        }
    }
}

async fn send(
    app: &Router,
    method: Method,
    path: &str,
    body: Option<&str>,
    call: &Call,
) -> (StatusCode, serde_json::Value, axum::http::HeaderMap) {
    let mut req = Request::builder().method(method).uri(path);
    if let Some(o) = call.origin {
        req = req.header(header::ORIGIN, o);
    }
    if let Some(s) = call.site {
        req = req.header("sec-fetch-site", s);
    }
    if let Some(t) = &call.token {
        req = req.header("x-pistachio-csrf", t);
    }
    if let Some(b) = &call.bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {b}"));
    }
    if let Some(c) = &call.cookie {
        req = req.header(header::COOKIE, format!("pistachio_session={c}"));
    }
    if let Some(h) = call.host {
        req = req.header(header::HOST, h);
    }
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .expect("request");
    let resp = app.clone().oneshot(req).await.expect("response");
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .expect("body");
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json, headers)
}

fn refusal_code(json: &serde_json::Value) -> &str {
    json["error"]["code"].as_str().unwrap_or("")
}

/// The four cross-site writes are refused with 403; the dashboard's write is
/// not. Returns the dashboard write's status and body for the caller to check.
async fn assert_guarded(
    app: &Router,
    method: Method,
    path: &str,
    body: Option<&str>,
) -> (StatusCode, serde_json::Value) {
    let no_token = Call {
        origin: Some(OWN),
        site: Some("same-origin"),
        ..Default::default()
    };
    let wrong_token = Call {
        token: Some("0".repeat(64)),
        ..no_token.clone()
    };
    let foreign_origin = Call {
        origin: Some(EVIL),
        site: None,
        ..Call::dashboard()
    };
    let cross_site = Call {
        origin: None,
        site: Some("cross-site"),
        ..Call::dashboard()
    };
    // Collect every case before failing, so one run shows each one.
    let mut failures = Vec::new();
    for (name, call, code) in [
        ("no token", &no_token, "csrf_token_missing"),
        ("wrong token", &wrong_token, "csrf_token_invalid"),
        ("foreign Origin", &foreign_origin, "cross_origin_refused"),
        ("cross-site fetch", &cross_site, "cross_site_refused"),
    ] {
        let (status, json, _) = send(app, method.clone(), path, body, call).await;
        if status != StatusCode::FORBIDDEN || refusal_code(&json) != code {
            failures.push(format!(
                "{method} {path} with {name}: want 403 {code}, got {status} {json}"
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    let (status, json, _) = send(app, method.clone(), path, body, &Call::dashboard()).await;
    assert_ne!(
        status,
        StatusCode::FORBIDDEN,
        "{method} {path} from the dashboard must pass, got {json}"
    );
    (status, json)
}

async fn reached() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({ "reached": true }))
}

/// The normal-mode doors at their exact methods and paths, stub handlers.
fn normal_mode_app(gateway: bool) -> Router {
    let doors = Router::new()
        .route("/admin/api/setup/private-key", post(reached))
        .route("/admin/api/sessions", get(reached).post(reached))
        .route("/admin/api/sessions/:session_id", delete(reached))
        .route("/admin/api/sessions/batch", post(reached))
        .route("/admin/api/sessions/refresh", post(reached))
        .route("/admin/api/sessions/close-expired", post(reached))
        .route("/admin/api/operations/reclaim", post(reached))
        .route("/admin/api/wallet/withdraw-stakes", post(reached))
        .route("/admin/api/plan", get(reached).post(reached))
        .route("/admin/api/plan/start", post(reached))
        .route("/admin/api/plan/stop", post(reached))
        .route("/admin/api/templates/:id/activate", post(reached))
        .route("/admin/api/setup/reload", post(reached))
        .route("/inference/v1/chat/completions", post(reached));
    csrf::apply(
        doors,
        CsrfConfig {
            port: PORT,
            gateway,
        },
    )
}

async fn assert_reached(app: &Router, method: Method, path: &str) {
    let (status, json) = assert_guarded(app, method.clone(), path, Some("{}")).await;
    assert_eq!(status, StatusCode::OK, "{method} {path}");
    assert_eq!(json["reached"], true, "{method} {path}");
}

#[tokio::test]
async fn normal_mode_private_key_door() {
    test_home();
    assert_reached(
        &normal_mode_app(false),
        Method::POST,
        "/admin/api/setup/private-key",
    )
    .await;
}

#[tokio::test]
async fn normal_mode_session_doors() {
    test_home();
    let app = normal_mode_app(false);
    for path in [
        "/admin/api/sessions",
        "/admin/api/sessions/batch",
        "/admin/api/sessions/refresh",
        "/admin/api/sessions/close-expired",
        "/admin/api/operations/reclaim",
    ] {
        assert_reached(&app, Method::POST, path).await;
    }
    assert_reached(&app, Method::DELETE, "/admin/api/sessions/0xabc").await;
}

#[tokio::test]
async fn normal_mode_withdraw_stakes_door() {
    test_home();
    assert_reached(
        &normal_mode_app(false),
        Method::POST,
        "/admin/api/wallet/withdraw-stakes",
    )
    .await;
}

#[tokio::test]
async fn normal_mode_plan_doors() {
    test_home();
    let app = normal_mode_app(false);
    for path in [
        "/admin/api/plan/start",
        "/admin/api/plan",
        "/admin/api/plan/stop",
        "/admin/api/templates/starter/activate",
    ] {
        assert_reached(&app, Method::POST, path).await;
    }
}

#[tokio::test]
async fn reads_inference_and_reload_need_no_token() {
    test_home();
    let app = normal_mode_app(false);
    let bare = Call::default();
    for (method, path) in [
        (Method::GET, "/admin/api/sessions"),
        (Method::GET, "/admin/api/plan"),
        (Method::POST, "/inference/v1/chat/completions"),
        (Method::POST, "/admin/api/setup/reload"),
    ] {
        let (status, json, _) = send(&app, method.clone(), path, Some("{}"), &bare).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {json}");
    }
}

#[tokio::test]
async fn setup_mode_private_key_door() {
    test_home();
    let app = setup_mode_router(PORT, vec![]);
    let (status, json) = assert_guarded(
        &app,
        Method::POST,
        "/admin/api/setup/private-key",
        Some(BAD_KEY_BODY),
    )
    .await;
    // The production handler answered: it read the body and refused the bad key.
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json["error"]
        .as_str()
        .unwrap_or("")
        .contains("Invalid private key"));
}

#[tokio::test]
async fn error_mode_private_key_door() {
    test_home();
    let app = error_mode_router(PORT, false, ErrorModeStatus::default(), vec![]);
    let (status, _) = assert_guarded(
        &app,
        Method::POST,
        "/admin/api/setup/private-key",
        Some(BAD_KEY_BODY),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn error_mode_clear_wallet_door_keeps_the_config_until_the_dashboard_asks() {
    let home = test_home();
    assert_eq!(std::env::var_os("HOME").as_deref(), Some(home.as_os_str()));
    let config = home.join(".pistachio").join("config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "# canary, no key\n").unwrap();

    let app = error_mode_router(PORT, false, ErrorModeStatus::default(), vec![]);
    let path = "/admin/api/setup/clear-wallet";
    for call in [
        Call {
            origin: Some(EVIL),
            ..Default::default()
        },
        Call {
            origin: Some(OWN),
            token: Some("0".repeat(64)),
            ..Default::default()
        },
        Call {
            origin: Some(EVIL),
            ..Call::dashboard()
        },
    ] {
        let (status, json, _) = send(&app, Method::POST, path, None, &call).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
        assert!(
            config.exists(),
            "a refused clear-wallet must not delete the config"
        );
    }
    let (status, json, _) = send(&app, Method::POST, path, None, &Call::dashboard()).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert!(
        !config.exists(),
        "the dashboard's clear-wallet deletes the config"
    );
}

#[tokio::test]
async fn token_door_answers_its_own_origin_only() {
    test_home();
    for app in [
        normal_mode_app(false),
        setup_mode_router(PORT, vec![]),
        error_mode_router(PORT, false, ErrorModeStatus::default(), vec![]),
    ] {
        for call in [
            Call {
                site: Some("same-origin"),
                ..Default::default()
            },
            Call::default(),
        ] {
            let (status, json, headers) =
                send(&app, Method::GET, csrf::TOKEN_PATH, None, &call).await;
            assert_eq!(status, StatusCode::OK, "{json}");
            assert_eq!(json["token"], token());
            assert_eq!(headers[header::CACHE_CONTROL], "no-store");
            assert!(headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
        }
        for call in [
            Call {
                origin: Some(EVIL),
                ..Default::default()
            },
            Call {
                site: Some("cross-site"),
                ..Default::default()
            },
            Call {
                site: Some("same-site"),
                ..Default::default()
            },
        ] {
            let (status, json, _) = send(&app, Method::GET, csrf::TOKEN_PATH, None, &call).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
            assert!(json.get("token").is_none());
        }
    }
}

#[tokio::test]
async fn error_mode_answers_no_cors_to_a_foreign_origin() {
    test_home();
    let app = error_mode_router(PORT, false, ErrorModeStatus::default(), vec![]);
    let req = Request::builder()
        .method(Method::OPTIONS)
        .uri("/admin/api/setup/private-key")
        .header(header::ORIGIN, EVIL)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
        .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert!(
        resp.headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none(),
        "error mode must not answer CORS for another site"
    );
}

#[tokio::test]
async fn a_valid_gateway_bearer_needs_no_token_but_a_cookie_does() {
    test_home();
    let key = "pst_zed_w5_test_bearer_0123456789";
    std::env::set_var("GATEWAY_API_KEY", key);
    let app = normal_mode_app(true);
    let path = "/admin/api/plan/start";

    let bearer = Call {
        bearer: Some(key.to_string()),
        ..Default::default()
    };
    let (status, json, _) = send(&app, Method::POST, path, None, &bearer).await;
    assert_eq!(status, StatusCode::OK, "a scripted bearer caller: {json}");

    let wrong_bearer = Call {
        bearer: Some("pst_not_a_key".to_string()),
        ..Default::default()
    };
    let (status, json, _) = send(&app, Method::POST, path, None, &wrong_bearer).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(refusal_code(&json), "csrf_token_missing");

    let bearer_from_evil = Call {
        origin: Some(EVIL),
        ..bearer.clone()
    };
    let (status, _, _) = send(&app, Method::POST, path, None, &bearer_from_evil).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "a foreign Origin is refused even with a bearer"
    );

    let cookie = Call {
        cookie: Some(key.to_string()),
        ..Default::default()
    };
    let (status, json, _) = send(&app, Method::POST, path, None, &cookie).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "a session cookie is ambient: {json}"
    );
    assert_eq!(refusal_code(&json), "csrf_token_missing");

    std::env::remove_var("GATEWAY_API_KEY");
}

#[tokio::test]
async fn gateway_mode_takes_the_dashboard_under_its_own_host() {
    test_home();
    let app = normal_mode_app(true);
    let path = "/admin/api/wallet/withdraw-stakes";
    let own_host = Call {
        origin: Some("https://gw.example.com"),
        host: Some("gw.example.com"),
        ..Call::dashboard()
    };
    let (status, json, _) = send(&app, Method::POST, path, None, &own_host).await;
    assert_eq!(status, StatusCode::OK, "{json}");

    let other = Call {
        origin: Some(EVIL),
        ..own_host
    };
    let (status, json, _) = send(&app, Method::POST, path, None, &other).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");

    // Local mode never trusts the Host header: a DNS-rebinding page has a
    // matching Origin and Host that are not loopback.
    let local = normal_mode_app(false);
    let rebind = Call {
        origin: Some("http://rebind.example:19377"),
        host: Some("rebind.example:19377"),
        ..Call::dashboard()
    };
    let (status, json, _) = send(&local, Method::POST, path, None, &rebind).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
}
