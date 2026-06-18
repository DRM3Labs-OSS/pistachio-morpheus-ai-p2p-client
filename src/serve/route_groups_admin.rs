//! Additional route-group builders (admin management, claims, telemetry).

use crate::MorpheusClient;
use axum::routing::{delete, get, patch, post, put};
use axum::Router;
use std::sync::Arc;

use crate::routes;

type ApiRouter = Router<Arc<MorpheusClient>>;

/// API key + group management, template CRUD, preferences, database, RPC, TCP.
pub(super) fn management_routes() -> ApiRouter {
    Router::new()
        // --- Key management ---
        .route("/admin/api/keys", get(routes::keys::list_api_keys))
        .route("/admin/api/keys", post(routes::keys::create_api_key))
        .route(
            "/admin/api/keys/:key_id",
            delete(routes::keys::revoke_api_key),
        )
        .route(
            "/admin/api/keys/:key_id",
            patch(routes::keys::update_api_key),
        )
        .route(
            "/admin/api/keys/:key_id/usage",
            get(routes::keys::get_key_usage),
        )
        .route("/admin/api/groups", get(routes::keys::list_api_groups))
        .route("/admin/api/groups", post(routes::keys::create_api_group))
        .route("/admin/api/usage", get(routes::keys::get_aggregate_usage))
        // --- Template management ---
        .route(
            "/admin/api/templates",
            get(routes::templates::list_templates),
        )
        .route(
            "/admin/api/templates",
            post(routes::templates::create_template),
        )
        .route(
            "/admin/api/templates",
            delete(routes::templates::delete_all_templates),
        )
        .route(
            "/admin/api/templates/reset",
            post(routes::templates::reset_templates),
        )
        .route(
            "/admin/api/templates/:id",
            get(routes::templates::get_template),
        )
        .route(
            "/admin/api/templates/:id",
            put(routes::templates::update_template),
        )
        .route(
            "/admin/api/templates/:id",
            delete(routes::templates::delete_template),
        )
        .route(
            "/admin/api/templates/:id/activate",
            post(routes::templates::activate_template),
        )
        // --- Preferences ---
        .route(
            "/admin/api/preferences",
            get(routes::templates::get_preferences),
        )
        .route(
            "/admin/api/preferences",
            put(routes::templates::set_preferences),
        )
        // --- Database management ---
        .route("/admin/api/database/stats", get(routes::database::stats))
        .route("/admin/api/database", delete(routes::database::purge))
        .route("/admin/api/database/export", get(routes::database::export))
        .route(
            "/admin/api/database/tables/:name",
            delete(routes::database::clear_table),
        )
        .route(
            "/admin/api/database/rebuild-session-cache",
            post(routes::database::rebuild_session_cache),
        )
        // --- Base-chain RPC configuration (NOT Morpheus RPC) ---
        .route("/admin/api/rpc", get(routes::rpc::get_rpc_config))
        .route("/admin/api/rpc", put(routes::rpc::put_rpc_config))
        .route("/admin/api/rpc/test", post(routes::rpc::test_endpoint))
        .route("/admin/api/rpc/log", get(routes::rpc::get_rpc_log))
        .route("/admin/api/rpc/health", get(routes::rpc::get_rpc_health))
        // --- MOR-RPC TCP protocol log ---
        .route("/admin/api/tcp/log", get(routes::tcp::get_tcp_log))
        .route("/admin/api/tcp/stats", get(routes::tcp::get_tcp_stats))
        .route(
            "/admin/api/tcp/session/:session_id",
            get(routes::tcp::get_tcp_session_trace),
        )
}

/// Session claims (consumer lane mutex) + telemetry routes.
pub(super) fn claims_telemetry_routes() -> ApiRouter {
    Router::new()
        // --- Session claims (consumer lane mutex) ---
        .route(
            "/inference/v1/sessions/claim",
            post(routes::claims::claim_session),
        )
        .route(
            "/inference/v1/sessions/release",
            post(routes::claims::release_session),
        )
        .route(
            "/inference/v1/sessions/mine",
            get(routes::claims::my_claims),
        )
        .route("/admin/api/claims", get(routes::claims::list_all_claims))
        .route(
            "/admin/api/claims/events",
            get(routes::claims::claim_events),
        )
        .route(
            "/admin/api/claims/:claim_id",
            delete(routes::claims::force_release_claim),
        )
        // --- Telemetry ---
        .route(
            "/admin/api/telemetry",
            get(routes::telemetry::get_telemetry),
        )
        .route(
            "/admin/api/telemetry/summary",
            get(routes::telemetry::get_telemetry_summary),
        )
        .route(
            "/admin/api/telemetry",
            delete(routes::telemetry::delete_telemetry),
        )
}
