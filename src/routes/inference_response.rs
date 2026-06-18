//! Response assembly for non-streaming chat completions, including the
//! `provenance`-gated receipt signing block.

use std::sync::Arc;

use crate::{ChatResponse, MorpheusClient};
use axum::http::StatusCode;
use axum::Json;

/// Build the final HTTP response for a chat completion, attaching `_pistachio`
/// metadata and (when the `provenance` feature is on) a signed receipt.
///
/// `body` and `max_tokens` are only read by the provenance signing block.
#[allow(unused_variables)]
pub(super) fn build_chat_response(
    result: crate::error::Result<ChatResponse>,
    client: &Arc<MorpheusClient>,
    pre_session_info: Option<(String, String, String)>,
    model_for_logging: &str,
    trace_id: &str,
    latency_ms: i64,
    body: &serde_json::Value,
    max_tokens: u32,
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
                .insert("_pistachio".to_string(), meta.clone());

            // Sign inference receipt over request + response (provenance covers both).
            // Only compiled in when the `provenance` feature is enabled.
            #[cfg(feature = "provenance")]
            if let Some(keypair) = crate::signer::get_or_create_signer() {
                let usage = json.get("usage").cloned().unwrap_or(serde_json::json!({}));
                let response_content = json
                    .get("choices")
                    .and_then(|c| c.get(0))
                    .and_then(|c| c.get("message"))
                    .and_then(|m| m.get("content"))
                    .cloned()
                    .unwrap_or(serde_json::json!(null));
                let sign_result = drm3_provenance::Receipt::builder("inference.chat")
                    .inputs(&serde_json::json!({
                        "model": model_for_logging,
                        "wallet": wallet_addr,
                        "messages": &body["messages"],
                        "max_tokens": max_tokens,
                    }))
                    .and_then(|b| {
                        b.outputs(&serde_json::json!({
                            "content": response_content,
                            "usage": usage,
                            "latency_ms": latency_ms,
                        }))
                    })
                    .map(|b| b.duration_ms(latency_ms as u64))
                    .and_then(|b| {
                        b.metadata(&serde_json::json!({
                            "_meta": {
                                "protocol": "drm3-provenance-v1",
                                "service": "pistachio",
                                "attestation": "This inference request and response were signed with Ed25519 by the Pistachio SDK. The signed_inputs contains the user prompt, signed_outputs contains the model response."
                            }
                        }))
                    })
                    .and_then(|b| b.sign(&keypair));
                match sign_result {
                    Ok(receipt) => {
                        json.as_object_mut().unwrap().insert(
                            "_drm3_provenance".to_string(),
                            serde_json::to_value(&receipt).unwrap_or_default(),
                        );
                    }
                    Err(e) => {
                        tracing::debug!("Provenance sign skipped: {}", e);
                    }
                }
            }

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
