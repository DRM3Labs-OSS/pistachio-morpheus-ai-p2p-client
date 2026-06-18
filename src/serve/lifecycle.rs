use axum::routing::{get, post};
use axum::Router;
use tower_http::cors::CorsLayer;

use crate::routes;

use super::setup::{default_ui_dist_paths, reduced_mode_app};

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

    let error_status = "error";

    let http_client = reqwest::Client::new();
    let wallet = crate::wallet::Wallet::new(&config).ok();
    let balances = if let Some(ref w) = wallet {
        w.balance(&http_client).await.ok()
    } else {
        None
    };
    let eth_balance = balances
        .as_ref()
        .map(|b| b.eth.clone())
        .unwrap_or("0".to_string());
    let mor_balance = balances
        .as_ref()
        .map(|b| b.mor.clone())
        .unwrap_or("0".to_string());

    let setup_routes = Router::new()
        .route("/admin/api/setup/private-key", post(routes::setup::set_private_key))
        .route("/admin/api/setup/clear-wallet", post(routes::setup::clear_wallet))
        .route("/admin/api/setup/reload", post(routes::setup::reload))
        .route("/admin/api/setup/diagnostic", get(routes::setup::diagnostic))
        .route("/inference/api/sdk/status", get({
            let wallet = wallet_addr.clone();
            let err = err_msg.clone();
            let status = error_status.to_string();
            let eth = eth_balance.clone();
            let mor = mor_balance.clone();
            move || async move {
                axum::Json(serde_json::json!({
                    "mode": status, "hasWallet": true, "walletAddress": wallet, "error": err,
                    "version": env!("CARGO_PKG_VERSION"), "eth": eth, "mor": mor
                }))
            }
        }))
        .route("/inference/health", get({
            let wallet = wallet_addr.clone();
            move || async move {
                axum::Json(serde_json::json!({
                    "status": "degraded", "version": env!("CARGO_PKG_VERSION"), "wallet": wallet,
                }))
            }
        }));

    let app = reduced_mode_app("error_mode", setup_routes, default_ui_dist_paths());
    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any);
    let app = app.layer(cors);

    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;

    println!("  {y}Running in degraded mode{x}");
    println!();
    println!("  {g}Dashboard:{x} http://localhost:{port}");
    println!();

    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}

pub(crate) async fn bind_with_recovery(
    port: u16,
    addr: &str,
) -> anyhow::Result<tokio::net::TcpListener> {
    match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => Ok(l),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            let y = "\x1b[33m";
            let g = "\x1b[32m";
            let d = "\x1b[2m";
            let bo = "\x1b[1m";
            let x = "\x1b[0m";

            eprintln!();
            eprintln!(
                "  {y}{bo}Port {} is in use. Attempting to clean up...{x}",
                port
            );

            let my_pid = std::process::id();
            let mut cleaned = false;

            if let Ok(output) = std::process::Command::new("sh")
                .arg("-c")
                .arg("pgrep -fi pistachio")
                .output()
            {
                let pids = String::from_utf8_lossy(&output.stdout);
                for pid_str in pids.lines() {
                    if let Ok(pid) = pid_str.trim().parse::<u32>() {
                        if pid != my_pid {
                            eprintln!("  {d}Stopping stale pistachio process (PID {})...{x}", pid);
                            let _ = std::process::Command::new("kill")
                                .arg(pid_str.trim())
                                .output();
                            cleaned = true;
                        }
                    }
                }
            }

            if let Ok(output) = std::process::Command::new("sh")
                .arg("-c")
                .arg(format!("lsof -ti :{}", port))
                .output()
            {
                let pids = String::from_utf8_lossy(&output.stdout);
                for pid_str in pids.lines() {
                    if let Ok(pid) = pid_str.trim().parse::<u32>() {
                        if pid != my_pid {
                            eprintln!("  {d}Stopping process on port {} (PID {})...{x}", port, pid);
                            let _ = std::process::Command::new("kill")
                                .arg(pid_str.trim())
                                .output();
                            cleaned = true;
                        }
                    }
                }
            }

            if cleaned {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                match tokio::net::TcpListener::bind(addr).await {
                    Ok(l) => {
                        eprintln!("  {g}Port {} recovered. Starting server.{x}", port);
                        eprintln!();
                        Ok(l)
                    }
                    Err(_) => {
                        eprintln!();
                        eprintln!("  Port {} is still in use after cleanup.", port);
                        suggest_ports(port, g);
                        Err(anyhow::anyhow!("Port {} is in use.", port))
                    }
                }
            } else {
                eprintln!();
                eprintln!("  Port {} is held by another application.", port);
                suggest_ports(port, g);
                Err(anyhow::anyhow!("Port {} is in use.", port))
            }
        }
        Err(e) => Err(e.into()),
    }
}

fn suggest_ports(port: u16, g: &str) {
    let x = "\x1b[0m";
    let mut available = Vec::new();
    for p in (port + 1)..=(port + 10) {
        if std::net::TcpListener::bind(format!("0.0.0.0:{}", p)).is_ok() {
            available.push(p);
            if available.len() >= 3 {
                break;
            }
        }
    }
    if !available.is_empty() {
        eprintln!("  {g}Try:{x}");
        for p in &available {
            eprintln!("    pistachio serve --port {}", p);
        }
        eprintln!();
    }
}

pub(crate) async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = terminate => {} }
    crate::startup::set_process_state(crate::startup::ProcessState::ShuttingDown);
    tracing::info!("Shutdown signal received, draining connections...");
}
