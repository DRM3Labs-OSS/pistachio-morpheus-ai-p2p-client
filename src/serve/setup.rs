//! Setup-mode and reduced-mode server constructors.
//!
//! Used when the server starts without a valid wallet or encounters an error
//! during initialization.

use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

use super::EmbeddedUi;

/// Default UI dist candidate paths used by `reduced_mode_app` in production.
///
/// Checked in order; the first existing directory is the source of truth for the
/// reduced-mode SPA shell.
pub fn default_ui_dist_paths() -> Vec<std::path::PathBuf> {
    vec![
        std::path::PathBuf::from("ui/dist"),
        std::path::PathBuf::from("../ui/dist"),
    ]
}

/// Build a reduced-mode router (used by setup-mode and error-mode) from a set of
/// setup routes and a list of candidate UI dist paths.
///
/// Unserved `/admin/api/*` and `/inference/api/*` paths get a JSON 503 so the UI
/// never tries to `JSON.parse("<!doctype html>...")`. Everything else falls through
/// to the SPA shell. Tests pass their own tempdir here; production passes
/// `default_ui_dist_paths()`.
pub fn reduced_mode_app(
    reason: &'static str,
    setup_routes: Router,
    ui_dist_paths: Vec<std::path::PathBuf>,
) -> Router {
    setup_routes.fallback(get(reduced_mode_fallback_with_paths(reason, ui_dist_paths)))
}

/// Fallback handler used by the reduced routers (setup-mode and error-mode).
///
/// Path-prefix dispatch:
///   - `/admin/api/*` and `/inference/api/*` that didn't match a registered
///     setup route get a JSON 503 so the UI never tries to
///     `JSON.parse("<!doctype html>...")`.
///   - Everything else gets the SPA shell. Filesystem branch uses
///     `tower_http::ServeDir`, which normalizes `..` segments before resolving
///     against the served root. A traversal attempt lands outside the
///     directory as a 404, which then falls through to `ServeFile` on
///     `index.html` (the SPA shell). Embedded branch looks up the literal
///     asset key in rust-embed's flat map; there is no filesystem walk and
///     therefore no parent-ref interpretation by construction.
///
/// Uses `ServeDir::fallback(...)` rather than `not_found_service(...)`.
/// The latter wraps the fallback in `SetStatus::new(..., NOT_FOUND)`, which
/// would rewrite the SPA shell's 200 into a 404 and break deep-link hydration.
pub fn reduced_mode_fallback_with_paths(
    reason: &'static str,
    ui_dist_paths: Vec<std::path::PathBuf>,
) -> impl Fn(
    axum::extract::Request,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = axum::response::Response> + Send>>
       + Clone
       + Send
       + Sync
       + 'static {
    // Resolve the fs branch once; ServeDir clones cheaply per request.
    let fs_service = ui_dist_paths
        .iter()
        .find(|p| p.exists())
        .map(|ui| ServeDir::new(ui).fallback(ServeFile::new(ui.join("index.html"))));

    move |req: axum::extract::Request| {
        let fs_service = fs_service.clone();
        Box::pin(async move {
            let path = req.uri().path();
            if path.starts_with("/admin/api/") || path.starts_with("/inference/api/") {
                return (
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    axum::Json(serde_json::json!({
                        "error": "sdk_not_ready",
                        "reason": reason,
                        "detail": "SDK is in a reduced mode (setup or error). This endpoint is not available yet. See /inference/api/sdk/status for details.",
                        "path": path,
                    })),
                )
                    .into_response();
            }

            if let Some(svc) = fs_service {
                return svc.oneshot(req).await.into_response();
            }

            // Embedded branch. rust-embed's `get(key)` is a HashMap lookup on
            // compile-time-baked asset names; it cannot walk the filesystem.
            let clean_path = path.trim_start_matches('/');
            let lookup = if clean_path.is_empty() || !clean_path.contains('.') {
                "index.html"
            } else {
                clean_path
            };
            match EmbeddedUi::get(lookup) {
                Some(file) => {
                    let mime = mime_guess::from_path(lookup)
                        .first_or_text_plain()
                        .to_string();
                    (
                        [(axum::http::header::CONTENT_TYPE, mime)],
                        file.data.to_vec(),
                    )
                        .into_response()
                }
                None => match EmbeddedUi::get("index.html") {
                    Some(idx) => (
                        [(axum::http::header::CONTENT_TYPE, "text/html".to_string())],
                        idx.data.to_vec(),
                    )
                        .into_response(),
                    None => (axum::http::StatusCode::NOT_FOUND, "UI not available").into_response(),
                },
            }
        })
    }
}

/// Setup mode: returns minimal SDK status indicating no wallet
pub(crate) async fn setup_mode_status() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "mode": "setup",
        "hasWallet": false,
        "hasApiKey": false,
        "isGateway": false,
        "status": "setup",
        "version": env!("CARGO_PKG_VERSION"),
        "message": "No wallet configured. Set your private key to get started."
    }))
}

/// Setup-RPC mode: wallet exists but no user-provided RPC endpoint.
pub(crate) async fn setup_rpc_mode_status() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "mode": "setup_rpc",
        "hasWallet": true,
        "hasRpc": false,
        "hasApiKey": false,
        "isGateway": false,
        "status": "setup_rpc",
        "version": env!("CARGO_PKG_VERSION"),
        "message": "No RPC endpoint configured. Add a Base RPC endpoint to get started."
    }))
}

pub(crate) async fn startup_progress() -> axum::Json<serde_json::Value> {
    let progress = crate::startup::get();
    axum::Json(serde_json::to_value(progress).unwrap_or_default())
}
