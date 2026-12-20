use crate::chain_writes::ChainWriteStore;
use crate::plan::PlanManager;
use crate::receipt_store::ReceiptStore;
use crate::rpc_store::RpcStore;
use crate::session_meta_store::SessionMetaStore;
use crate::template_store::TemplateStore;
use crate::MorpheusClient;
use std::sync::Arc;
use tokio::sync::RwLock;

use super::plan_init::init_plan_manager;
use super::router::build_api_routes;
use super::ui::build_ui_layer;
use super::EmbeddedUi;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_normal_mode(
    port: u16,
    config: crate::Config,
    has_wallet: bool,
    g: &str,
    _b: &str,
    y: &str,
    d: &str,
    bo: &str,
    x: &str,
) -> anyhow::Result<()> {
    // In local/open mode (no auth gate) bind loopback only: with
    // GATEWAY_REQUIRE_AUTH off, the admin and inference plane is
    // unauthenticated, so it must not be reachable from the network.
    // Binding 0.0.0.0 is reserved for when the auth gate is installed.
    let bind_host = if super::middleware::auth_gate_enabled() {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };
    // Bind the port IMMEDIATELY so the loading page can connect
    // while we do the heavy chain init (session loading can take 60s+).
    let addr = format!("{}:{}", bind_host, port);
    let startup_listener = super::lifecycle::bind_with_recovery(port, &addr).await?;
    let shutdown_signal = Arc::new(tokio::sync::Notify::new());
    let startup_handle = super::bootstrap::spawn_startup_health_server(
        startup_listener,
        Arc::clone(&shutdown_signal),
    );

    let early_health_store: Option<Arc<crate::model_health_store::ModelHealthStore>> =
        crate::model_health_store::ModelHealthStore::open()
            .map(Arc::new)
            .ok();
    let early_session_meta = Arc::new(SessionMetaStore::open().map_err(|e| anyhow::anyhow!(e))?);
    let client = match MorpheusClient::new(config.clone()).await {
        Ok(mut c) => {
            c.health_store = early_health_store.clone();
            c.telemetry = crate::telemetry_store::TelemetryStore::open()
                .ok()
                .map(Arc::new);
            c.session_meta = Some(early_session_meta.clone());
            Arc::new(c)
        }
        Err(e) => {
            shutdown_signal.notify_one();
            startup_handle.await.ok();
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            return super::error_mode::run_error_mode(port, config, e.into(), y, d, g, x).await;
        }
    };

    {
        let bid_model_ids = client.build_bid_model_id_map().await;
        if !bid_model_ids.is_empty() {
            let mut pool = client.session_manager.pool_mut().await;
            pool.rekey_by_marketplace(&bid_model_ids);
        }
        let pool = client.session_manager.pool().await;
        client.lanes.update_from_pool(&pool).await;
    }

    let lane_stats = client.lane_stats().await;
    let session_stats = client.session_stats().await;
    let total_sessions: usize = session_stats.values().sum();
    if has_wallet {
        println!(
            "Loaded {} sessions, {} lanes available",
            total_sessions, lane_stats.max
        );
    }

    {
        use crate::logs::{self, LogCategory};
        logs::info_with_data(
            LogCategory::System,
            "SDK Server started",
            serde_json::json!({
                "port": port,
                "sessions": total_sessions,
                "lanes": lane_stats.max,
                "version": env!("CARGO_PKG_VERSION"),
            }),
        )
        .await;
    }

    let template_store = Arc::new(TemplateStore::open().map_err(|e| anyhow::anyhow!(e))?);
    let rpc_store = Arc::new(RpcStore::open().map_err(|e| anyhow::anyhow!(e))?);
    match rpc_store.list() {
        Ok(rows) if !rows.is_empty() => {
            println!(
                "  Base RPC: {} endpoint(s) from settings store (top: {})",
                rows.len(),
                rows[0].url
            );
        }
        Ok(_) if config.has_user_rpc() => {
            println!("  Base RPC: loaded from BASE_RPC_URLS env var")
        }
        Ok(_) => println!("  Base RPC: built-in 10-peer free Base mainnet pool (drm3-rpc-pool)"),
        Err(e) => tracing::warn!("rpc_store list failed: {e}"),
    }

    let stock_defs = PlanManager::get_templates();
    match template_store.seed_stock_if_empty(&stock_defs) {
        Ok(0) => {}
        Ok(n) => println!("  {d}Seeded:{x}    {g}{n} stock templates{x}"),
        Err(e) => tracing::warn!("Failed to seed stock templates: {}", e),
    }

    let fly_machine_id = std::env::var("FLY_MACHINE_ID").unwrap_or_default();
    let is_plan_primary = if let Ok(primary_id) = std::env::var("PLAN_PRIMARY_MACHINE") {
        fly_machine_id == primary_id
    } else {
        std::env::var("PLAN_PRIMARY")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(true)
    };
    let plan_manager = Arc::new(RwLock::new(PlanManager::new()));
    let plan_port: Arc<u16> = Arc::new(port);
    let operation_registry = crate::operations::OperationRegistry::new();
    let model_health_store = early_health_store.unwrap_or_else(|| {
        Arc::new(crate::model_health_store::ModelHealthStore::open().expect("model health store"))
    });
    let chain_writes = Arc::new(ChainWriteStore::open().map_err(|e| anyhow::anyhow!(e))?);
    let receipt_store = Arc::new(ReceiptStore::open().map_err(|e| anyhow::anyhow!(e))?);
    client
        .session_manager
        .set_receipt_store(Arc::clone(&receipt_store));
    if let Err(e) = receipt_store.delete_empty_model_receipts() {
        tracing::warn!("Failed to clean stale empty-model receipts: {}", e);
    }
    let session_meta = early_session_meta;

    if let Some(wallet_addr) = client.config.wallet_address.as_deref() {
        if !wallet_addr.is_empty() {
            let rpc_url = crate::rpc::DEFAULT_RPC_ENDPOINTS
                .first()
                .map(|s| s.to_string())
                .unwrap_or_else(|| client.config.get_rpc_url().to_string());
            let wallet_owned = wallet_addr.to_string();
            let _stop = crate::session::reconcile::start(
                rpc_url,
                wallet_owned,
                receipt_store.clone(),
                crate::session::reconcile::DEFAULT_INTERVAL_SECS,
            );
            std::mem::forget(_stop);
        }
    }

    if let Some(wallet_addr) = client.config.wallet_address.as_deref() {
        let _ = (wallet_addr, &chain_writes);
    }
    init_plan_manager(
        &template_store,
        &plan_manager,
        &client,
        is_plan_primary,
        port,
    )
    .await;

    let _cache_url = client.config.cache_url.clone();

    let telemetry_store = Arc::new(
        crate::telemetry_store::TelemetryStore::open()
            .map_err(|e| anyhow::anyhow!("TelemetryStore init failed: {}", e))?,
    );
    let keystore = Arc::new(crate::keystore::KeyStore::open().map_err(|e| anyhow::anyhow!(e))?);

    let claim_store = super::bootstrap::open_claim_store_with_idle_release(&client)?;

    let access_config = super::bootstrap::build_access_config(&keystore);

    let cors = super::bootstrap::build_cors(port);

    let api_routes = build_api_routes(
        client.clone(),
        plan_manager,
        plan_port,
        operation_registry,
        model_health_store,
        chain_writes,
        receipt_store.clone(),
        session_meta.clone(),
        keystore.clone(),
        template_store.clone(),
        rpc_store.clone(),
        claim_store.clone(),
        telemetry_store.clone(),
        access_config.clone(),
        cors,
    );

    let ssr_client = client.clone();
    let api_routes = api_routes.with_state(client);

    let ui_dist_paths = [
        std::path::PathBuf::from("ui/dist"),
        std::path::PathBuf::from("../ui/dist"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.join("ui/dist")))
            .unwrap_or_default(),
    ];
    let ui_dist = ui_dist_paths
        .iter()
        .find(|p| p.join("index.html").exists())
        .cloned();
    let has_embedded_ui = EmbeddedUi::get("index.html").is_some();
    let app = build_ui_layer(api_routes, ui_dist, has_embedded_ui, ssr_client);
    // The admin write guard sits inside the auth gate: the gate answers first.
    let app = super::csrf::apply(
        app,
        super::csrf::CsrfConfig {
            port,
            gateway: super::middleware::auth_gate_enabled(),
        },
    );

    // GATEWAY_REQUIRE_AUTH alone decides whether the gate is installed.
    // GATEWAY_INSTANCE is a display label and never a reason to leave the
    // admin and inference plane open (see middleware::auth_gate_enabled).
    let app = if super::middleware::auth_gate_enabled() {
        app.layer(axum::middleware::from_fn(
            super::middleware::gateway_auth_gate,
        ))
    } else {
        app
    };
    let app = app.layer(axum::middleware::from_fn(
        super::middleware::connection_limiter,
    ));

    let has_ui = ui_dist_paths.iter().any(|p| p.join("index.html").exists()) || has_embedded_ui;
    super::bootstrap::print_ready_banner(port, has_ui, has_wallet, g, y, d, bo, x);

    // Shut down the startup health server and rebind with the full app
    shutdown_signal.notify_one();
    startup_handle.await.ok();
    tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

    let addr = format!("{}:{}", bind_host, port);
    let listener = super::lifecycle::bind_with_recovery(port, &addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(super::lifecycle::shutdown_signal())
        .await?;
    Ok(())
}
