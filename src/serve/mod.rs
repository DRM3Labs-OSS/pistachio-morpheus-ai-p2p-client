mod bootstrap;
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
use axum::routing::{get, post, put};
use axum::Router;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

use crate::routes;

use self::setup::{setup_mode_status, setup_rpc_mode_status, startup_progress};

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
        ("cache_url", "DRM3_CACHE_URL"),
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
        let wallet_source = if std::env::var("PISTACHIO_PRIVATE_KEY").is_ok()
            || std::env::var("MORPHEUS_PRIVATE_KEY").is_ok()
        {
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

    if !config.has_user_rpc() {
        return run_rpc_setup_mode(port, y, d, g, x).await;
    }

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

    let setup_routes = Router::new()
        .route(
            "/admin/api/setup/private-key",
            post(routes::setup::set_private_key),
        )
        .route("/admin/api/setup/reload", post(routes::setup::reload))
        .route("/inference/api/sdk/status", get(setup_mode_status))
        .route("/inference/health", get(setup_mode_status))
        .route("/inference/api/startup", get(startup_progress));

    let app = reduced_mode_app("setup_mode", setup_routes, default_ui_dist_paths());
    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any);
    let app = app.layer(cors);

    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("  {g}Ready{x} — open the app or paste your key at http://localhost:{port}");
    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}

async fn run_rpc_setup_mode(port: u16, y: &str, d: &str, g: &str, x: &str) -> anyhow::Result<()> {
    println!("  {y}⚠ No RPC endpoint configured{x}");
    println!("  {d}Add a Base RPC endpoint via UI or CLI...{x}");
    println!();
    println!("  {g}Dashboard:{x}  http://localhost:{port}");
    println!("  {d}CLI:{x}       pistachio config set rpc-url https://base-mainnet.g.alchemy.com/v2/YOUR_KEY");
    println!();

    let rpc_store = Arc::new(RpcStore::open().map_err(|e| anyhow::anyhow!(e))?);
    let rpc_routes = Router::new()
        .route("/admin/api/rpc", get(routes::rpc::get_rpc_config))
        .route("/admin/api/rpc", put(routes::rpc::put_rpc_config))
        .route("/admin/api/rpc/test", post(routes::rpc::test_endpoint))
        .route("/admin/api/setup/reload", post(routes::setup::reload))
        .route("/inference/api/sdk/status", get(setup_rpc_mode_status))
        .route("/inference/health", get(setup_rpc_mode_status))
        .route("/inference/api/startup", get(startup_progress))
        .layer(axum::Extension(rpc_store));

    let app = reduced_mode_app("setup_rpc", rpc_routes, default_ui_dist_paths());
    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any);
    let app = app.layer(cors);

    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("  {g}Ready{x} — open the app or add an RPC endpoint at http://localhost:{port}");
    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}
