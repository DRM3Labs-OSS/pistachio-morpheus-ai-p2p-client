//! Reduced-mode fallback router — path traversal + API 503 + SPA deep-link.
//!
//! Step 1 of v0.11.17 accounting stability. Lands red:
//!   - `path_traversal_blocked` fails against the hand-joined
//!     `ui_dir.join(clean_path)` code path that leaks parent files when the
//!     request path contains `..` segments.
//!
//! Step 2 replaces the hand-rolled fallback with `tower_http::ServeDir` for
//! the filesystem branch (which sanitizes `..`) and `rust-embed`'s flat
//! asset list for the embedded branch (which cannot interpret parent refs).
//! After Step 2 all three tests pass.
//!
//! The harness boots the reduced-mode router against an ephemeral TCP
//! listener and sends raw HTTP requests so `..` segments survive the wire
//! (reqwest + most HTTP clients normalize `..` before transmission, which
//! would hide the bug).

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::routing::{get, post, Router};
use pistachio::serve::{reduced_mode_app, setup_mode_router};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tower::ServiceExt;

/// Build a tempdir shaped like the real repo: `$root/Cargo.toml` sits two
/// levels above `$root/ui/dist`, so the canonical `/../../Cargo.toml` probe
/// can actually reach a file through the hand-joined traversal. Returns the
/// tempdir root and the UI dist path inside it.
fn make_fixture() -> (TempDir, std::path::PathBuf) {
    let root = tempfile::tempdir().expect("tempdir");

    // Fake Cargo.toml — its contents are what a successful traversal would
    // leak. The `[package]` marker is the assertion anchor.
    std::fs::write(
        root.path().join("Cargo.toml"),
        b"[package]\nname = \"fake-traversal-target\"\n",
    )
    .expect("write fake Cargo.toml");

    let ui_dist = root.path().join("ui").join("dist");
    std::fs::create_dir_all(&ui_dist).expect("create ui/dist");
    std::fs::write(
        ui_dist.join("index.html"),
        b"<!doctype html><html><body>SERVE_FALLBACK_SPA</body></html>",
    )
    .expect("write index.html");
    std::fs::write(
        ui_dist.join("app.js"),
        b"/* SERVE_FALLBACK_APPJS */ console.log('app');",
    )
    .expect("write app.js");

    (root, ui_dist)
}

async fn boot_reduced_mode() -> (std::net::SocketAddr, TempDir) {
    let (root, ui_dist) = make_fixture();

    let setup_routes = Router::new()
        .route(
            "/admin/api/setup/reload",
            post(|| async { axum::Json(serde_json::json!({"ok": true})) }),
        )
        .route(
            "/inference/api/sdk/status",
            get(|| async { axum::Json(serde_json::json!({"mode": "test"})) }),
        );

    let app = reduced_mode_app("setup_mode", setup_routes, vec![ui_dist]);

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral");
    let addr = listener.local_addr().expect("local_addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    (addr, root)
}

/// Send a raw HTTP/1.1 GET using a literal request-target (no normalization).
/// Returns `(status_code, full_response_text)`.
async fn raw_get(addr: std::net::SocketAddr, raw_path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    let req = format!("GET {raw_path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",);
    stream.write_all(req.as_bytes()).await.expect("write");
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.expect("read");
    let text = String::from_utf8_lossy(&buf).to_string();
    let status = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    (status, text)
}

fn split_body(full: &str) -> &str {
    full.find("\r\n\r\n")
        .map(|i| &full[i + 4..])
        .unwrap_or(full)
}

#[tokio::test]
async fn path_traversal_blocked() {
    let (addr, _root) = boot_reduced_mode().await;
    let (status, full) = raw_get(addr, "/../../Cargo.toml").await;
    let body = split_body(&full);

    assert!(
        !body.contains("[package]"),
        "path traversal leaked Cargo.toml (body should not contain '[package]'). \
         status={status}, body:\n{body}"
    );
    assert!(
        !body.contains("fake-traversal-target"),
        "path traversal leaked Cargo.toml name field. status={status}, body:\n{body}"
    );
    assert_ne!(
        status, 0,
        "no status parsed from response; transport likely failed:\n{full}"
    );
    assert!(
        status == 404 || status == 403 || (status == 200 && body.contains("SERVE_FALLBACK_SPA")),
        "expected 404/403 or SPA 200, got status={status}. body:\n{body}"
    );
}

#[tokio::test]
async fn admin_api_unserved_returns_503_json() {
    let (addr, _root) = boot_reduced_mode().await;
    let (status, full) = raw_get(addr, "/admin/api/bogus").await;
    let body = split_body(&full);

    assert_eq!(status, 503, "expected 503. full response:\n{full}");
    assert!(
        body.contains("\"error\":\"sdk_not_ready\""),
        "expected sdk_not_ready JSON body, got:\n{body}"
    );
    assert!(
        body.contains("\"reason\":\"setup_mode\""),
        "expected reason=setup_mode, got:\n{body}"
    );
}

#[tokio::test]
async fn inference_api_unserved_returns_503_json() {
    let (addr, _root) = boot_reduced_mode().await;
    let (status, full) = raw_get(addr, "/inference/api/some-endpoint").await;
    let body = split_body(&full);

    assert_eq!(status, 503, "expected 503. full response:\n{full}");
    assert!(
        body.contains("\"error\":\"sdk_not_ready\""),
        "expected sdk_not_ready JSON body, got:\n{body}"
    );
}

#[tokio::test]
async fn spa_deep_link_serves_index_html() {
    let (addr, _root) = boot_reduced_mode().await;
    let (status, full) = raw_get(addr, "/admin/sessions").await;
    let body = split_body(&full);

    assert_eq!(
        status, 200,
        "SPA deep-link should return index.html (200). status={status}, body:\n{body}"
    );
    assert!(
        body.contains("SERVE_FALLBACK_SPA"),
        "expected the fixture index.html body marker. got:\n{body}"
    );
}

#[tokio::test]
async fn static_asset_served_from_fs() {
    let (addr, _root) = boot_reduced_mode().await;
    let (status, full) = raw_get(addr, "/app.js").await;
    let body = split_body(&full);

    assert_eq!(
        status, 200,
        "static asset request should hit fs. status={status}, body:\n{body}"
    );
    assert!(
        body.contains("SERVE_FALLBACK_APPJS"),
        "expected app.js body marker. got:\n{body}"
    );
}

#[tokio::test]
async fn setup_serves_dashboard_and_health_without_credentials() {
    let (_root, ui_dist) = make_fixture();
    let app = setup_mode_router(19377, vec![ui_dist]);

    let health = app
        .clone()
        .oneshot(
            Request::get("/inference/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    let body = to_bytes(health.into_body(), 8192).await.unwrap();
    let status: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status["mode"], "setup");
    assert_eq!(status["hasWallet"], false);

    let dashboard = app
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(dashboard.status(), StatusCode::OK);
    let body = to_bytes(dashboard.into_body(), 8192).await.unwrap();
    assert!(std::str::from_utf8(&body)
        .unwrap()
        .contains("SERVE_FALLBACK_SPA"));
}
