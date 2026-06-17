//! UI serving layer for normal mode: filesystem SPA, embedded UI, or API-only.

use crate::ssr::inject_ssr;
use crate::MorpheusClient;
use axum::Router;
use std::sync::Arc;

use super::EmbeddedUi;

pub(super) fn build_ui_layer(
    api_routes: Router,
    ui_dist: Option<std::path::PathBuf>,
    has_embedded_ui: bool,
    ssr_client: Arc<MorpheusClient>,
) -> Router {
    if let Some(ui_path) = ui_dist {
        println!("  UI: filesystem ({}) [SSR enabled]", ui_path.display());
        let ui_path_fs = ui_path.clone();
        let ssr_client_fs = ssr_client.clone();
        let spa_fallback = axum::routing::get(move |uri: axum::http::Uri| {
            let ui_path = ui_path_fs.clone();
            let ssr_client = ssr_client_fs.clone();
            async move {
                use axum::response::IntoResponse;
                let req_path = uri.path().trim_start_matches('/');
                if !req_path.is_empty() && req_path.contains('.') && !req_path.contains("..") {
                    let file_path = ui_path.join(req_path);
                    if let Ok(contents) = std::fs::read(&file_path) {
                        let mime = mime_guess::from_path(req_path)
                            .first_or_octet_stream()
                            .to_string();
                        let cache = if req_path.starts_with("assets/") {
                            "public, max-age=31536000, immutable"
                        } else {
                            "no-cache"
                        };
                        return (
                            [
                                (axum::http::header::CONTENT_TYPE, mime),
                                (axum::http::header::CACHE_CONTROL, cache.to_string()),
                            ],
                            contents,
                        )
                            .into_response();
                    }
                }
                let index_path = ui_path.join("index.html");
                let ssr_path = format!("/{}", req_path);
                match std::fs::read(&index_path) {
                    Ok(html) => {
                        let injected = inject_ssr(&html, &ssr_client, &ssr_path).await;
                        (
                            [
                                (axum::http::header::CONTENT_TYPE, "text/html".to_string()),
                                (axum::http::header::CACHE_CONTROL, "no-cache".to_string()),
                            ],
                            injected,
                        )
                            .into_response()
                    }
                    Err(_) => (axum::http::StatusCode::NOT_FOUND, "Not found").into_response(),
                }
            }
        });
        api_routes.fallback(spa_fallback)
    } else if has_embedded_ui {
        println!("  UI: embedded in binary [SSR enabled]");
        use axum::response::IntoResponse;
        let embed_handler = {
            let ssr_client = ssr_client.clone();
            axum::routing::get(move |uri: axum::http::Uri| {
                let ssr_client = ssr_client.clone();
                async move {
                    let uri_path = uri.path().to_string();
                    let path = uri_path.trim_start_matches('/');
                    let path = if path.is_empty() { "index.html" } else { path };
                    match EmbeddedUi::get(path) {
                        Some(content) => {
                            if path == "index.html" || !path.contains('.') {
                                let html = match EmbeddedUi::get("index.html") {
                                    Some(idx) => idx.data.to_vec(),
                                    None => content.data.to_vec(),
                                };
                                let injected = inject_ssr(&html, &ssr_client, &uri_path).await;
                                (
                                    [
                                        (axum::http::header::CONTENT_TYPE, "text/html".to_string()),
                                        (axum::http::header::CACHE_CONTROL, "no-cache".to_string()),
                                    ],
                                    injected,
                                )
                                    .into_response()
                            } else {
                                let mime = mime_guess::from_path(path)
                                    .first_or_octet_stream()
                                    .to_string();
                                let cache = if path.starts_with("assets/") {
                                    "public, max-age=31536000, immutable"
                                } else {
                                    "no-cache"
                                };
                                (
                                    [
                                        (axum::http::header::CONTENT_TYPE, mime),
                                        (axum::http::header::CACHE_CONTROL, cache.to_string()),
                                    ],
                                    content.data.to_vec(),
                                )
                                    .into_response()
                            }
                        }
                        None => match EmbeddedUi::get("index.html") {
                            Some(index) => {
                                let injected =
                                    inject_ssr(&index.data, &ssr_client, &uri_path).await;
                                (
                                    [
                                        (axum::http::header::CONTENT_TYPE, "text/html".to_string()),
                                        (axum::http::header::CACHE_CONTROL, "no-cache".to_string()),
                                    ],
                                    injected,
                                )
                                    .into_response()
                            }
                            None => {
                                (axum::http::StatusCode::NOT_FOUND, "Not found").into_response()
                            }
                        },
                    }
                }
            })
        };
        api_routes.fallback(embed_handler)
    } else {
        println!("  UI: not available (API only)");
        println!("  Build UI with: cd ui && npm run build");
        api_routes
    }
}
