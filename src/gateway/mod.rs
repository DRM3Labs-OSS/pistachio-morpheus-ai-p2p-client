//! Inference gateway mode (`pistachio gateway`).

mod handlers;

use axum::routing::{get, post};
use axum::{Extension, Router};
use rusty_mor_staked_inference_sdk::MorpheusClient;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

/// Run the `pistachio gateway` HTTP server.
pub async fn run(port: u16, api_key: Option<String>) -> anyhow::Result<()> {
    // Gateway mode: inference-only, auth required
    if let Some(ref key) = api_key {
        std::env::set_var("GATEWAY_API_KEY", key);
    }
    std::env::set_var("GATEWAY_REQUIRE_AUTH", "true");

    println!("Starting inference gateway (auth required)...");
    let client = Arc::new(MorpheusClient::from_env().await?);

    let lane_stats = client.lane_stats().await;
    let session_stats = client.session_stats().await;
    let total_sessions: usize = session_stats.values().sum();
    println!(
        "Loaded {} sessions, {} lanes available",
        total_sessions, lane_stats.max
    );

    let access_config = Arc::new(rusty_mor_staked_inference_sdk::access::AccessConfig::from_env());
    println!(
        "Auth: required (admin emails: {}, API keys: {})",
        access_config.admin_emails.len(),
        access_config.api_keys.len()
    );

    if access_config.api_keys.is_empty() && access_config.admin_emails.is_empty() {
        eprintln!("WARNING: No gateway API keys or admin emails configured.");
        eprintln!("  Set GATEWAY_API_KEY=<key> or GATEWAY_ADMIN_EMAILS=<emails>");
        eprintln!("  Without auth credentials, all requests will be rejected.");
    }

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let cache_url = client.config.cache_url.clone();

    let app = Router::new()
        .route("/inference/health", get(handlers::gw_health))
        .route("/inference/v1/chat/completions", post(handlers::gw_chat))
        .route(
            "/inference/v1/messages",
            post(handlers::gw_anthropic_messages),
        )
        .route("/inference/v1/models", get(handlers::gw_models))
        .route("/inference/api/auth/me", get(handlers::gw_auth_me))
        .layer(Extension(access_config))
        .layer(cors)
        .with_state(client);

    // Serve gateway UI if available
    let ui_dist = std::path::PathBuf::from("ui/dist");
    let app = if ui_dist.join("index.html").exists() {
        use tower_http::services::{ServeDir, ServeFile};
        let serve_dir =
            ServeDir::new(&ui_dist).not_found_service(ServeFile::new(ui_dist.join("index.html")));
        println!("Serving UI from: {}", ui_dist.display());
        app.fallback_service(serve_dir)
    } else {
        println!("API-only mode (no UI)");
        app
    };

    let addr = format!("0.0.0.0:{}", port);
    println!("Starting inference gateway on {}", addr);
    println!();
    println!("Cache: {}", cache_url);
    println!();
    println!("Gateway Endpoints (auth required):");
    println!("  GET  /inference/health              - Health check");
    println!("  GET  /inference/v1/models           - Available models");
    println!("  POST /inference/v1/chat/completions - Chat (OpenAI-compatible)");
    println!("  POST /inference/v1/messages         - Chat (Anthropic/Claude)");
    println!("  GET  /inference/api/auth/me         - Current identity");
    println!();

    if let Some(ref key) = api_key {
        let masked = if key.len() > 8 {
            format!("{}...{}", &key[..4], &key[key.len() - 4..])
        } else {
            "****".to_string()
        };
        println!("API Key: {}", masked);
    }
    println!();

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
