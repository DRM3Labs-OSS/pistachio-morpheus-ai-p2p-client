mod bootstrap;
pub mod csrf;
mod error_mode;
mod landing_page;
pub(crate) mod lifecycle;
mod login_page;
pub(crate) mod middleware;
mod normal;
mod plan_init;
mod route_groups;
mod route_groups_admin;
mod router;
pub mod setup;
mod ui;

use crate::rpc_store::RpcStore;
use axum::routing::{get, post};
use axum::Router;

use crate::routes;

use self::setup::{setup_mode_status, startup_progress};

pub use self::error_mode::{error_mode_router, ErrorModeStatus};
pub use self::setup::{default_ui_dist_paths, reduced_mode_app, reduced_mode_fallback_with_paths};

#[derive(rust_embed::RustEmbed)]
#[folder = "ui/dist/"]
#[prefix = ""]
pub struct EmbeddedUi;

fn apply_config_file() {
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return,
    };
    let pistachio_path = home.join(".pistachio").join("config.toml");
    let mor_path = home.join(".mor").join("config.toml");
    let config_path = if pistachio_path.exists() {
        pistachio_path
    } else if mor_path.exists() {
        mor_path
    } else {
        return;
    };
    let contents = match std::fs::read_to_string(&config_path) {
        Ok(c) => c,
        Err(_) => return,
    };
    let table: toml::Table = match contents.parse() {
        Ok(t) => t,
        Err(_) => return,
    };
    let mappings = [
        ("private_key", "PISTACHIO_PRIVATE_KEY"),
        ("api_key", "PISTACHIO_API_KEY"),
        ("port", "PISTACHIO_PORT"),
        ("rpc_url", "BASE_RPC_URLS"),
    ];
    for (toml_key, env_key) in mappings {
        if std::env::var(env_key).is_err() {
            if let Some(val) = table.get(toml_key).and_then(|v| v.as_str()) {
                std::env::set_var(env_key, val);
            }
        }
    }
}

pub async fn run(port: u16) -> anyhow::Result<()> {
    apply_config_file();
    if std::env::var("PISTACHIO_PRIVATE_KEY").is_err() {
        if let Some(kc_key) = crate::wallet_keychain::load_private_key() {
            std::env::set_var("PISTACHIO_PRIVATE_KEY", kc_key);
        }
    }
    // Make this process's admin write token now, before any door can answer.
    let _ = crate::csrf_token::token();

    if std::env::var("BASE_RPC_URLS").is_err() {
        if let Ok(store) = RpcStore::open() {
            if let Ok(endpoints) = store.list() {
                if !endpoints.is_empty() {
                    let urls: Vec<String> = endpoints.iter().map(|e| e.url.clone()).collect();
                    std::env::set_var("BASE_RPC_URLS", urls.join(","));
                    tracing::info!("Loaded {} RPC endpoint(s) from settings store", urls.len());
                }
            }
        }
    }

    if std::env::var("GATEWAY_REQUIRE_AUTH").is_err() {
        std::env::set_var("GATEWAY_REQUIRE_AUTH", "false");
    }

    let g = "\x1b[32m";
    let b = "\x1b[34m";
    let y = "\x1b[33m";
    let _r = "\x1b[31m";
    let d = "\x1b[2m";
    let bo = "\x1b[1m";
    let x = "\x1b[0m";

    println!();
    println!("  {bo}{g}PISTACHIO{x} {d}v{}{x}", env!("CARGO_PKG_VERSION"));
    println!();

    let config = crate::Config::from_env()?;
    let has_wallet = config.has_wallet();

    if !has_wallet {
        return run_setup_mode(port, y, d, g, x).await;
    }

    {
        let wallet_addr = config.wallet_address.as_deref().unwrap_or("unknown");
        let wallet_source = if std::env::var("PISTACHIO_PRIVATE_KEY").is_ok() {
            "env"
        } else {
            "config"
        };
        let short_addr = if wallet_addr.len() > 10 {
            format!(
                "{}...{}",
                &wallet_addr[..6],
                &wallet_addr[wallet_addr.len() - 4..]
            )
        } else {
            wallet_addr.to_string()
        };
        println!(
            "  {d}Wallet:{x}   {g}{}{x} {d}(from {}){x}",
            short_addr, wallet_source
        );
    }

    // Pistachio ships with a built-in 10-peer free Base mainnet RPC pool
    // (`drm3-rpc-pool`), so fresh installs boot straight into normal mode
    // without requiring a paid RPC key. Users can still add custom endpoints
    // anytime via Settings > RPC or `BASE_RPC_URLS`.
    println!("  {d}Dashboard:{x} {bo}{g}http://localhost:{}{x}", port);
    println!();
    println!("Loading marketplace data...");

    normal::run_normal_mode(port, config, has_wallet, g, b, y, d, bo, x).await
}

async fn run_setup_mode(port: u16, y: &str, d: &str, g: &str, x: &str) -> anyhow::Result<()> {
    println!("  {y}⚠ No staking wallet configured{x}");
    println!("  {d}Waiting for key via UI or CLI...{x}");
    println!();
    println!("  {g}Dashboard:{x}  http://localhost:{port}");
    println!("  {d}CLI:{x}       pistachio config set private-key");
    println!();

    let app = setup_mode_router(port, default_ui_dist_paths());

    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("  {g}Ready{x} - open the app or paste your key at http://localhost:{port}");
    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}

/// The setup-mode app (no wallet yet): the wallet-key door, reload, the status
/// doors and the SPA shell, behind the admin write guard.
///
/// No CORS layer: this router writes the staking private key, so it never
/// answers CORS for any origin. `run_setup_mode` binds it to loopback only,
/// since setup runs before any auth gate exists.
pub fn setup_mode_router(port: u16, ui_dist_paths: Vec<std::path::PathBuf>) -> Router {
    let setup_routes = Router::new()
        .route(
            "/admin/api/setup/generate-wallet",
            post(routes::setup::generate_wallet),
        )
        .route(
            "/admin/api/setup/private-key",
            post(routes::setup::set_private_key),
        )
        .route("/admin/api/setup/reload", post(routes::setup::reload))
        .route("/inference/api/sdk/status", get(setup_mode_status))
        .route("/inference/health", get(setup_mode_status))
        .route("/inference/api/startup", get(startup_progress));
    let app = reduced_mode_app("setup_mode", setup_routes, ui_dist_paths);
    csrf::apply(
        app,
        csrf::CsrfConfig {
            port,
            gateway: false,
        },
    )
}
