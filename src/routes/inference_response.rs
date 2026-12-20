//! Response assembly for non-streaming chat completions, including the
//! `provenance`-gated receipt signing block.

use std::sync::Arc;

use crate::{ChatResponse, MorpheusClient};
use axum::http::StatusCode;
use axum::Json;

/// Build the final HTTP response for a chat completion, attaching `_pistachio`
/// metadata and (when the `provenance` feature is on) a signed receipt.
pub(super) fn build_chat_response(
    result: crate::error::Result<ChatResponse>,
    client: &Arc<MorpheusClient>,
    pre_session_info: Option<(String, String, String)>,
    model_for_logging: &str,
    trace_id: &str,
    latency_ms: i64,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match result {
        Ok(response) => {
            let mut json = serde_json::to_value(response).unwrap();
            let wallet_addr = client.wallet().address().to_string();

            // Build morpheus_meta with session/lane info, latency, and trace_id
            let meta = if let Some((ref sid, ref provider, ref stake)) = pre_session_info {
                let stake_mor = stake.parse::<u128>().unwrap_or(0) as f64 / 1e18;
                serde_json::json!({
                    "session_id": sid,
                    "provider": provider,
                    "stake_mor": format!("{:.4}", stake_mor),
                    "model": model_for_logging,
                    "wallet": wallet_addr,
                    "trace_id": trace_id,
                    "latency_ms": latency_ms,
                })
            } else {
                serde_json::json!({
                    "model": model_for_logging,
                    "wallet": wallet_addr,
                    "trace_id": trace_id,
                    "latency_ms": latency_ms,
                })
            };
            json.as_object_mut()
                .unwrap()
                .insert("_pistachio".to_string(), meta);

            Ok(Json(json))
        }
        Err(e) => {
            let (status, Json(mut json)) = crate::access::sdk_error_to_response(&e);
            let wallet_addr = client.config.wallet_address.as_deref().unwrap_or("unknown");
            let meta = if let Some((ref sid, ref provider, ref stake)) = pre_session_info {
                let stake_mor = stake.parse::<u128>().unwrap_or(0) as f64 / 1e18;
                serde_json::json!({
                    "session_id": sid,
                    "provider": provider,
                    "stake_mor": format!("{:.4}", stake_mor),
                    "model": model_for_logging,
                    "wallet": wallet_addr,
                    "trace_id": trace_id,
                    "latency_ms": latency_ms,
                    "error": true,
                })
            } else {
                serde_json::json!({
                    "model": model_for_logging,
                    "wallet": wallet_addr,
                    "trace_id": trace_id,
                    "latency_ms": latency_ms,
                    "error": true,
                })
            };
            json.as_object_mut()
                .unwrap()
                .insert("_pistachio".to_string(), meta);
            Err((status, Json(json)))
        }
    }
}
