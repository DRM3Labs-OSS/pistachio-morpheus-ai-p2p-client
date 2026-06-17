//! Small bootstrap helpers for normal-mode startup.

use crate::access::{AccessConfig, ApiKeyConfig, Role};
use crate::keystore::KeyStore;
use crate::session::claims::ClaimStore;
use crate::MorpheusClient;
use axum::Router;
use std::sync::Arc;
use tokio::sync::Notify;
use tower_http::cors::CorsLayer;

/// Open the consumer-lane claim store and spawn the 60s idle-release loop.
pub(super) fn open_claim_store_with_idle_release(
    client: &Arc<MorpheusClient>,
) -> anyhow::Result<Arc<ClaimStore>> {
    let mut claim_store_inner =
        ClaimStore::open().map_err(|e| anyhow::anyhow!("ClaimStore init failed: {}", e))?;
    claim_store_inner.set_lane_manager(Arc::clone(&client.lanes));
    let claim_store = Arc::new(claim_store_inner);
    {
        let cs = Arc::clone(&claim_store);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(60));
            loop {
                interval.tick().await;
                let _ = cs.release_idle().await;
            }
        });
    }
    Ok(claim_store)
}

/// Build the CORS layer with the localhost + Tauri allow-list.
pub(super) fn build_cors(port: u16) -> CorsLayer {
    let allowed_origins = [
        format!("http://localhost:{}", port).parse().unwrap(),
        format!("http://127.0.0.1:{}", port).parse().unwrap(),
        "http://localhost:3031".parse().unwrap(),
        "tauri://localhost".parse().unwrap(),
        "https://tauri.localhost".parse().unwrap(),
    ];
    CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any)
}

/// Spawn the temporary "starting" health server that answers on the bound port
/// while heavy chain init runs. It shuts down when `shutdown` is notified.
pub(super) fn spawn_startup_health_server(
    startup_listener: tokio::net::TcpListener,
    shutdown: Arc<Notify>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let health = axum::routing::get(|| async {
            axum::Json(serde_json::json!({
                "status": "starting",
                "product": "Pistachio",
                "version": env!("CARGO_PKG_VERSION"),
                "timestamp": chrono::Utc::now().to_rfc3339(),
            }))
        });
        let app = Router::new()
            .route("/inference/health", health.clone())
            .route("/inference/api/sdk/status", health)
            .fallback(|| async {
                (
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    "Pistachio is starting up...",
                )
            });
        axum::serve(startup_listener, app.into_make_service())
            .with_graceful_shutdown(async move { shutdown.notified().await })
            .await
            .ok();
    })
}

/// Build the access config from env vars, folding in keystore keys when auth is
/// required (gateway mode).
pub(super) fn build_access_config(keystore: &Arc<KeyStore>) -> Arc<AccessConfig> {
    let mut access_config = AccessConfig::from_env();
    if access_config.require_auth {
        if let Ok(keys) = keystore.list_keys(false, None) {
            for k in keys {
                let role = match k.role.as_str() {
                    "admin" => Role::Admin,
                    _ => Role::Inference,
                };
                access_config.api_keys.insert(
                    k.key.clone(),
                    ApiKeyConfig {
                        role,
                        name: k.name.clone(),
                    },
                );
            }
        }
        println!(
            "Auth: required (env keys + keystore: {})",
            access_config.api_keys.len()
        );
    } else {
        println!("Auth: open (local mode — no API key needed, wallet + MOR stake)");
    }
    Arc::new(access_config)
}

/// Print the "ready" banner shown once the full app is about to bind.
#[allow(clippy::too_many_arguments)]
pub(super) fn print_ready_banner(
    port: u16,
    has_ui: bool,
    has_wallet: bool,
    g: &str,
    y: &str,
    d: &str,
    bo: &str,
    x: &str,
) {
    println!();
    println!();
    if has_ui {
        println!("  {d}Dashboard:{x} {bo}{g}http://localhost:{}{x}", port);
    }
    let mode_str = if has_wallet {
        format!("{g}full{x}")
    } else {
        format!("{y}limited (wallet required){x}")
    };
    println!("  {d}Mode:{x}      {}", mode_str);
    println!("  {d}Port:{x}      {}", port);
    println!();
}
