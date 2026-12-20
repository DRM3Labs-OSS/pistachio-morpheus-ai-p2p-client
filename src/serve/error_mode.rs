//! Error mode: the wallet is configured but the client failed to load. The
//! server keeps the setup doors (set or clear the wallet key, reload) so the
//! person can fix it from the dashboard.

use axum::routing::{get, post};
use axum::Router;

use crate::routes;

use super::csrf::{self, CsrfConfig};
use super::setup::{default_ui_dist_paths, reduced_mode_app};

/// What `/inference/api/sdk/status` reports in error mode.
#[derive(Clone, Debug, Default)]
pub struct ErrorModeStatus {
    pub wallet: String,
    pub error: String,
    pub eth: String,
    pub mor: String,
}

/// The error-mode app: the setup doors, the status doors and the SPA shell,
/// behind the localhost CORS allow-list and the admin write guard.
pub fn error_mode_router(
    port: u16,
    gateway: bool,
    status: ErrorModeStatus,
    ui_dist_paths: Vec<std::path::PathBuf>,
) -> Router {
    let wallet = status.wallet.clone();
    let setup_routes = Router::new()
        .route("/admin/api/setup/private-key", post(routes::setup::set_private_key))
        .route("/admin/api/setup/clear-wallet", post(routes::setup::clear_wallet))
        .route("/admin/api/setup/reload", post(routes::setup::reload))
        .route("/admin/api/setup/diagnostic", get(routes::setup::diagnostic))
        .route(
            "/inference/api/sdk/status",
            get(move || {
                let s = status.clone();
                async move {
                    axum::Json(serde_json::json!({
                        "mode": "error", "hasWallet": true, "walletAddress": s.wallet,
                        "error": s.error, "version": env!("CARGO_PKG_VERSION"),
                        "eth": s.eth, "mor": s.mor
                    }))
                }
            }),
        )
        .route(
            "/inference/health",
            get(move || {
                let wallet = wallet.clone();
                async move {
                    axum::Json(serde_json::json!({
                        "status": "degraded", "version": env!("CARGO_PKG_VERSION"), "wallet": wallet,
                    }))
                }
            }),
        );

    // The same localhost allow-list as normal mode. This router writes the
    // wallet key, so it never answers CORS for any origin.
    let app = reduced_mode_app("error_mode", setup_routes, ui_dist_paths)
        .layer(super::bootstrap::build_cors(port));
    csrf::apply(app, CsrfConfig { port, gateway })
}

pub(crate) async fn run_error_mode(
    port: u16,
    config: crate::Config,
    e: anyhow::Error,
    y: &str,
    _d: &str,
    g: &str,
    x: &str,
) -> anyhow::Result<()> {
    let err_msg = e.to_string();
    let wallet_addr = config.wallet_address.clone().unwrap_or_default();

    eprintln!("  {y}Failed to load: {}{x}", err_msg);
    eprintln!();

    let http_client = reqwest::Client::new();
    let wallet = crate::wallet::Wallet::new(&config).ok();
    let balances = if let Some(ref w) = wallet {
        w.balance(&http_client).await.ok()
    } else {
        None
    };
    let status = ErrorModeStatus {
        wallet: wallet_addr,
        error: err_msg,
        eth: balances
            .as_ref()
            .map(|b| b.eth.clone())
            .unwrap_or("0".to_string()),
        mor: balances
            .as_ref()
            .map(|b| b.mor.clone())
            .unwrap_or("0".to_string()),
    };

    // Same rule as normal mode: loopback unless the gateway auth gate is on,
    // and then the gate guards every door. Error mode keeps the wallet-key
    // doors, so the network must never reach them without the gate.
    let gateway = super::middleware::auth_gate_enabled();
    let app = error_mode_router(port, gateway, status, default_ui_dist_paths());
    let app = if gateway {
        app.layer(axum::middleware::from_fn(
            super::middleware::gateway_auth_gate,
        ))
    } else {
        app
    };
    let bind_host = if gateway { "0.0.0.0" } else { "127.0.0.1" };
    let listener = tokio::net::TcpListener::bind(format!("{bind_host}:{port}")).await?;

    println!("  {y}Running in degraded mode{x}");
    println!();
    println!("  {g}Dashboard:{x} http://localhost:{port}");
    println!();

    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}
