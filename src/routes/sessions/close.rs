//! Session closing handlers: DELETE /admin/api/sessions/:id and close-expired.

use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};

/// DELETE /admin/api/sessions/:session_id — close a single session
pub async fn close_session(
    State(client): State<Arc<MorpheusClient>>,
    Extension(registry): Extension<crate::operations::OperationRegistry>,
    Extension(chain_writes): Extension<Arc<crate::chain_writes::ChainWriteStore>>,
    Extension(receipts): Extension<Arc<crate::receipt_store::ReceiptStore>>,
    axum::extract::Path(session_id_hex): axum::extract::Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let session_id_clean = session_id_hex.strip_prefix("0x").unwrap_or(&session_id_hex);
    let session_bytes = match hex::decode(session_id_clean) {
        Ok(b) if b.len() == 32 => {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&b);
            arr
        }
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "Invalid session ID (expected 32-byte hex)"})),
            ));
        }
    };

    let session_scope = format!("close:{}", session_id_clean.to_lowercase());
    let operation_id = match registry
        .start_singleton(
            crate::operations::OperationKind::CloseSingle,
            &session_scope,
            1,
        )
        .await
    {
        crate::operations::StartOutcome::Started(id) => id,
        crate::operations::StartOutcome::AlreadyRunning(id) => {
            return Err((
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "error": "A close operation is already running for this session.",
                    "operation_id": id,
                })),
            ));
        }
    };

    match crate::operations::close::run_close(
        client.clone(),
        session_bytes,
        chain_writes,
        receipts,
        Some(&operation_id),
    )
    .await
    {
        Ok(crate::operations::close::CloseOutcome::Closed {
            session_id,
            tx_hash,
        }) => {
            registry
                .complete(
                    &operation_id,
                    serde_json::json!({
                        "success": true,
                        "sessionId": session_id.clone(),
                        "txHash": tx_hash.clone(),
                    }),
                )
                .await;
            client.chain_session_cache.invalidate();
            Ok(Json(serde_json::json!({
                "success": true,
                "sessionId": session_id,
                "txHash": tx_hash,
                "operation_id": operation_id,
            })))
        }
        Ok(crate::operations::close::CloseOutcome::AlreadyClosed { session_id }) => {
            let result = serde_json::json!({
                "success": true,
                "sessionId": session_id,
                "alreadyClosed": true,
                "message": "Session was already closed on-chain",
            });
            registry.complete(&operation_id, result.clone()).await;
            client.chain_session_cache.invalidate();
            Ok(Json(result))
        }
        Err(crate::operations::close::CloseError::SigningClient(e)) => {
            registry.fail(&operation_id, e.clone()).await;
            tracing::error!("Signing client error: {}", e);
            Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(
                    serde_json::json!({"error": "Failed to initialize wallet signing. Check private key and RPC config."}),
                ),
            ))
        }
        Err(crate::operations::close::CloseError::Pending(msg)) => {
            registry.fail(&operation_id, msg.clone()).await;
            Err((
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "error": msg,
                    "sessionId": format!("0x{}", session_id_clean),
                    "operation_id": operation_id,
                })),
            ))
        }
        Err(crate::operations::close::CloseError::Failed(msg)) => {
            registry.fail(&operation_id, msg.clone()).await;
            Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": msg,
                    "sessionId": format!("0x{}", session_id_clean),
                    "operation_id": operation_id,
                })),
            ))
        }
    }
}

/// POST /admin/api/sessions/close-expired — legacy blocking close-all-expired.
///
/// The real logic lives in `crate::operations::reclaim::run_reclaim`. This
/// handler starts an op, runs it inline, and returns the final result so
/// existing CLI / script callers keep their response shape. New UI code
/// should use `POST /admin/api/operations/reclaim` so it can show progress
/// and live logs instead of blocking.
pub async fn close_expired_sessions(
    State(client): State<Arc<MorpheusClient>>,
    Extension(registry): Extension<crate::operations::OperationRegistry>,
    Extension(chain_writes): Extension<Arc<crate::chain_writes::ChainWriteStore>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let wallet_scope = client.config.wallet_address.clone().unwrap_or_default();
    let id = match registry
        .start_singleton(crate::operations::OperationKind::Reclaim, &wallet_scope, 0)
        .await
    {
        crate::operations::StartOutcome::Started(id) => id,
        crate::operations::StartOutcome::AlreadyRunning(id) => {
            return Err((
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "error": "A reclaim operation is already running for this wallet.",
                    "operation_id": id,
                })),
            ));
        }
    };
    crate::operations::reclaim::run_reclaim(
        client.clone(),
        registry.clone(),
        chain_writes.clone(),
        id.clone(),
    )
    .await;
    match registry.get(&id).await {
        Some(op) => match op.result {
            Some(r) => Ok(Json(r)),
            None => Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": op.error.unwrap_or_else(|| "reclaim failed with no error".into()),
                })),
            )),
        },
        None => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "operation vanished from registry"})),
        )),
    }
}
