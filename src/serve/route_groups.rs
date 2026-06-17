//! Cohesive route-group builders for the normal-mode API table.
//!
//! Each function returns a `Router<Arc<MorpheusClient>>` for one functional
//! plane. `super::router::build_api_routes` merges them and applies the shared
//! extension/middleware layers.

use crate::MorpheusClient;
use axum::routing::{delete, get, post};
use axum::Router;
use std::sync::Arc;

use crate::routes;

use super::setup::startup_progress;

type ApiRouter = Router<Arc<MorpheusClient>>;

/// Inference plane: chat/messages, models, health, status, price, auth.
pub(super) fn inference_routes() -> ApiRouter {
    Router::new()
        .route(
            "/inference/v1/chat/completions",
            post(routes::inference::chat_completions),
        )
        .route(
            "/inference/v1/messages",
            post(routes::inference::anthropic_messages),
        )
        .route("/inference/v1/models", get(routes::models::models))
        .route("/inference/health", get(routes::health::health))
        .route("/inference/ping", get(routes::health::ping))
        .route("/llms.txt", get(routes::health::llms_txt))
        .route("/llms-full.txt", get(routes::health::llms_full_txt))
        .route("/inference/api/sdk/status", get(routes::health::sdk_status))
        .route("/inference/api/startup", get(startup_progress))
        .route("/inference/api/mor/price", get(routes::health::mor_price))
        .route("/inference/api/auth/me", get(crate::access::auth_me))
        .route("/inference/api/models", get(routes::models::models))
}

/// Session lifecycle + wallet/staking admin routes.
pub(super) fn session_routes() -> ApiRouter {
    Router::new()
        .route("/admin/api/auth/me", get(crate::access::auth_me))
        .route("/admin/api/sessions", get(routes::sessions::list_sessions))
        .route(
            "/admin/api/sessions",
            post(routes::sessions::create_session),
        )
        .route(
            "/admin/api/sessions/:session_id",
            delete(routes::sessions::close_session),
        )
        .route(
            "/admin/api/sessions/batch",
            post(routes::sessions::batch_create_sessions),
        )
        .route(
            "/admin/api/sessions/refresh",
            post(routes::sessions::refresh_sessions),
        )
        .route(
            "/admin/api/sessions/expired",
            get(routes::sessions::get_expired_sessions),
        )
        .route(
            "/admin/api/sessions/close-expired",
            post(routes::sessions::close_expired_sessions),
        )
        .route(
            "/admin/api/setup/private-key",
            post(routes::setup::set_private_key),
        )
        .route("/admin/api/wallet", get(routes::wallet::wallet_info))
        .route(
            "/admin/api/wallet/stakes-on-hold",
            get(routes::wallet::get_stakes_on_hold),
        )
        .route(
            "/admin/api/wallet/withdraw-stakes",
            post(routes::wallet::withdraw_stakes),
        )
}

/// Models, marketplace, health-tier, alerts, cache, logs, diagnostics.
pub(super) fn data_routes() -> ApiRouter {
    Router::new()
        .route("/admin/api/models", get(routes::models::models))
        .route("/admin/api/pricing", get(routes::models::get_pricing))
        .route(
            "/admin/api/marketplace",
            get(routes::models::get_marketplace),
        )
        .route(
            "/admin/api/marketplace/refresh",
            post(routes::models::refresh_marketplace),
        )
        .route("/admin/api/alerts", get(routes::health::get_alerts))
        .route("/admin/api/cache/status", get(routes::health::cache_status))
        .route("/admin/api/logs", get(routes::logs::get_logs))
        .route("/admin/api/logs/stream", get(routes::logs::stream_logs))
        .route(
            "/admin/api/logs/trace/:trace_id",
            get(routes::logs::get_logs_by_trace),
        )
        .route("/admin/ws/logs", get(routes::logs::ws_logs))
        // --- Model Health (three-tier: trace + timeseries + histogram) ---
        .route(
            "/admin/api/model-health",
            get(routes::model_health::get_summary)
                .post(routes::model_health::record_results)
                .delete(routes::model_health::clear_health),
        )
        .route(
            "/admin/api/model-health/histogram",
            get(routes::model_health::get_histogram),
        )
        .route(
            "/admin/api/model-health/timeseries/:model",
            get(routes::model_health::get_timeseries),
        )
        .route(
            "/admin/api/model-health/runs/:run_id",
            delete(routes::model_health::delete_run),
        )
        .route(
            "/admin/api/model-health/stats",
            get(routes::model_health::get_stats),
        )
        .route(
            "/admin/api/model-health/compact",
            post(routes::model_health::compact),
        )
        .route(
            "/admin/api/model-health/flush",
            post(routes::model_health::flush),
        )
        .route(
            "/admin/api/model-health/:model",
            get(routes::model_health::get_model_history),
        )
        .route(
            "/admin/api/diagnostic-report",
            get(routes::diagnostic::diagnostic_report),
        )
}

/// Operations, plan, and reclaim-mode routes.
pub(super) fn ops_routes() -> ApiRouter {
    Router::new()
        .route(
            "/admin/api/operations/reclaim",
            post(routes::operations::start_reclaim),
        )
        .route(
            "/admin/api/operations",
            get(routes::operations::list_active_operations)
                .delete(routes::operations::cancel_all_operations),
        )
        .route(
            "/admin/api/operations/:id",
            get(routes::operations::get_operation),
        )
        .route(
            "/admin/api/nonce/reset",
            post(routes::operations::reset_nonce),
        )
        .route("/admin/api/plan", get(routes::plan::get_plan_status))
        .route("/admin/api/plan", post(routes::plan::set_plan))
        .route("/admin/api/plan/start", post(routes::plan::start_plan))
        .route("/admin/api/plan/stop", post(routes::plan::stop_plan))
        .route(
            "/admin/api/plan/templates",
            get(routes::plan::get_plan_templates),
        )
        .route("/admin/api/plan/log", get(routes::plan::get_plan_log))
        // --- Reclaim mode: Auto (background tick) or Manual (user-initiated) ---
        .route(
            "/admin/api/reclaim/status",
            get(routes::plan::reclaim_status),
        )
        .route(
            "/admin/api/reclaim/auto",
            post(routes::plan::reclaim_set_auto),
        )
        .route(
            "/admin/api/reclaim/manual",
            post(routes::plan::reclaim_set_manual),
        )
        // --- Self-update (local CLI only — Tauri desktop has its own updater) ---
        .route(
            "/admin/api/update/context",
            get(routes::update::get_context),
        )
        .route(
            "/admin/api/update/install",
            post(routes::update::install_update),
        )
        // `/admin/catalog/models` deleted in v0.11.19 — `/admin/api/models` is the
        // single authoritative source for both static metadata and runtime overlay.
        .route("/admin/catalog/export", get(routes::models::catalog_export))
}
