//! Route table construction for the main (normal-mode) server.

use crate::chain_writes::ChainWriteStore;
use crate::plan::PlanManager;
use crate::receipt_store::ReceiptStore;
use crate::rpc_store::RpcStore;
use crate::session_meta_store::SessionMetaStore;
use crate::template_store::TemplateStore;
use crate::MorpheusClient;
use axum::{Extension, Router};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;

use super::{route_groups, route_groups_admin};

/// Build the full API route table for normal (wallet-configured) mode.
///
/// Returns the `Router` with all routes, extensions, and middleware applied
/// (except the SPA fallback, which is added by the caller). The route table
/// itself is assembled from cohesive groups in [`route_groups`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_api_routes(
    client: Arc<MorpheusClient>,
    plan_manager: Arc<RwLock<PlanManager>>,
    plan_port: Arc<u16>,
    operation_registry: crate::operations::OperationRegistry,
    model_health_store: Arc<crate::model_health_store::ModelHealthStore>,
    chain_writes: Arc<ChainWriteStore>,
    receipt_store: Arc<ReceiptStore>,
    session_meta: Arc<SessionMetaStore>,
    keystore: Arc<crate::keystore::KeyStore>,
    template_store: Arc<TemplateStore>,
    rpc_store: Arc<RpcStore>,
    claim_store: Arc<crate::session::claims::ClaimStore>,
    telemetry_store: Arc<crate::telemetry_store::TelemetryStore>,
    access_config: Arc<crate::access::AccessConfig>,
    cors: CorsLayer,
) -> Router<Arc<MorpheusClient>> {
    Router::new()
        .merge(route_groups::inference_routes())
        .merge(route_groups::session_routes())
        .merge(route_groups::data_routes())
        .merge(route_groups::ops_routes())
        .merge(route_groups_admin::management_routes())
        .merge(route_groups_admin::claims_telemetry_routes())
        .layer(Extension(plan_manager))
        .layer(Extension(plan_port))
        // 2026-04-27: RestakeGate controls background refresh preventive restake.
        // Flipped by plan start/stop routes. Synced with plan_enabled at boot.
        .layer(Extension(crate::routes::plan::RestakeGate(Arc::clone(
            &client.session_manager.restake_enabled_handle(),
        ))))
        .layer(Extension(crate::routes::plan::ReclaimModeGate(Arc::clone(
            &client.session_manager.reclaim_mode_handle(),
        ))))
        .layer(Extension(operation_registry))
        .layer(Extension(model_health_store))
        .layer(Extension(chain_writes))
        .layer(Extension(receipt_store))
        .layer(Extension(session_meta))
        .layer(Extension(keystore))
        .layer(Extension(claim_store))
        .layer(Extension(telemetry_store))
        .layer(Extension(template_store))
        .layer(Extension(rpc_store))
        .layer(Extension(access_config))
        .layer(Extension(Arc::new(
            crate::routes::inference::KeyLaneTracker::default(),
        )))
        .layer(axum::extract::DefaultBodyLimit::max(10 * 1024 * 1024)) // 10MB max request body (supports 100K-1M context prompts)
        .layer(cors)
}
