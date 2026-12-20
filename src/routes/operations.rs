//! HTTP handlers for the operations registry.
//!
//! The pattern is: POST starts an operation and returns its id immediately,
//! GET :id returns current status + (when done) an authoritative result.
//! The UI opens a modal keyed on the id, polls status, and tails
//! `/admin/ws/logs` filtered client-side by `trace_id == operation_id`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};

use crate::chain_writes::ChainWriteStore;
use crate::operations::{OperationKind, OperationRegistry, StartOutcome};
use crate::MorpheusClient;

/// POST /admin/api/operations/reclaim
///
/// Starts a reclaim (close-expired) operation in the background and returns
/// `{ operation_id }` immediately. The caller polls `GET /admin/api/operations/:id`
/// for status and tails logs filtered by `trace_id == operation_id`.
pub async fn start_reclaim(
    State(client): State<Arc<MorpheusClient>>,
    Extension(registry): Extension<OperationRegistry>,
    Extension(chain_writes): Extension<Arc<ChainWriteStore>>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    // Manual reclaim runs under `refresh_pause_guard()` + `start_singleton()` +
    // `chain_write_lock`, so it never overlaps with background Auto-Reclaim.
    // Do NOT switch `reclaim_mode` to Manual here — Auto-Reclaim stays ON by
    // default and resumes automatically once this manual pass finishes.
    // Total is zero-known up front. The runner updates total after it reads
    // the claimable list. Keeping it at 0 here is honest rather than guessing.
    let wallet_scope = client.config.wallet_address.clone().unwrap_or_default();
    let id = match registry
        .start_singleton(OperationKind::Reclaim, &wallet_scope, 0)
        .await
    {
        StartOutcome::Started(id) => id,
        StartOutcome::AlreadyRunning(id) => {
            return Ok((
                StatusCode::ACCEPTED,
                Json(serde_json::json!({
                    "operation_id": id,
                    "status": "running",
                    "already_running": true,
                })),
            ));
        }
    };

    let client_clone = client.clone();
    let registry_clone = registry.clone();
    let chain_writes_clone = chain_writes.clone();
    let id_clone = id.clone();
    let fail_registry = registry.clone();
    let fail_id = id.clone();
    tokio::spawn(async move {
        let result = tokio::spawn(async move {
            crate::operations::reclaim::run_reclaim(
                client_clone,
                registry_clone,
                chain_writes_clone,
                id_clone,
            )
            .await;
        })
        .await;
        if let Err(e) = result {
            tracing::error!("Reclaim task panicked: {}", e);
            fail_registry
                .fail(&fail_id, format!("Internal error: task panicked: {}", e))
                .await;
        }
    });

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "operation_id": id,
            "status": "running",
        })),
    ))
}

/// GET /admin/api/operations/:id
pub async fn get_operation(
    Path(id): Path<String>,
    Extension(registry): Extension<OperationRegistry>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match registry.get(&id).await {
        Some(op) => Ok(Json(serde_json::to_value(op).unwrap_or_default())),
        None => {
            tracing::warn!("Operation {} not found in registry", id);
            Err((
                StatusCode::NOT_FOUND,
                Json(
                    serde_json::json!({"error": format!("Operation {} expired or was cleaned up. The operation may have completed. Check the Activity Log.", id)}),
                ),
            ))
        }
    }
}

/// GET /admin/api/operations — list active (Running) operations.
pub async fn list_active_operations(
    Extension(registry): Extension<OperationRegistry>,
) -> Json<serde_json::Value> {
    let ops = registry.list_active().await;
    Json(serde_json::json!({ "active": ops }))
}

/// DELETE /admin/api/operations — cancel all running operations.
pub async fn cancel_all_operations(
    Extension(registry): Extension<OperationRegistry>,
) -> Json<serde_json::Value> {
    registry.cancel_all().await;
    Json(serde_json::json!({ "cancelled": true }))
}

/// POST /admin/api/nonce/reset — reconstruct the signing client with a fresh
/// CachedNonceManager. The new manager reads the nonce from chain via
/// eth_getTransactionCount, resetting the local counter. Use this after nonce
/// drift (dropped tx, mempool eviction, concurrent write conflict).
pub async fn reset_nonce(
    State(client): State<Arc<MorpheusClient>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match client.reset_signing_client().await {
        Ok(()) => Ok(Json(serde_json::json!({
            "success": true,
            "message": "Signing client reconstructed. Nonce re-read from chain.",
        }))),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": format!("Failed to reset signing client: {}", e),
            })),
        )),
    }
}
