//! Axum route handlers for `pistachio gateway`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Json};
use rusty_mor_staked_inference_sdk::{ChatRequest, Message, MorpheusClient};
use std::sync::Arc;

// Health endpoint — public (no auth required, like OpenAI)
pub(super) async fn gw_health(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let lane_stats = client.lane_stats().await;
    let cache_status = client.marketplace.status().await;
    Json(serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "mode": "gateway",
        "totalLanes": lane_stats.max,
        "activeLanes": lane_stats.active,
        "cache": {
            "url": cache_status.url,
            "connected": cache_status.connected,
        }
    }))
}

// Models endpoint — requires auth
pub(super) async fn gw_models(
    _auth: rusty_mor_staked_inference_sdk::access::Authenticated,
    State(client): State<Arc<MorpheusClient>>,
) -> Json<serde_json::Value> {
    let model_names = client.available_model_names().await;
    let models: Vec<serde_json::Value> = model_names
        .iter()
        .map(|name| serde_json::json!({ "id": name, "object": "model" }))
        .collect();
    Json(serde_json::json!({
        "object": "list",
        "data": models,
    }))
}

// Chat completions
pub(super) async fn gw_chat(
    auth: rusty_mor_staked_inference_sdk::access::Authenticated,
    State(client): State<Arc<MorpheusClient>>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let model = body["model"]
        .as_str()
        .unwrap_or("llama-3.3-70b")
        .to_string();
    let messages = body["messages"].as_array();
    let max_tokens = body["max_tokens"].as_u64().unwrap_or(32768) as u32;

    let messages = match messages {
        Some(msgs) => msgs
            .iter()
            .filter_map(|m| {
                let role = m["role"].as_str()?;
                let content = m["content"].as_str()?;
                Some(match role {
                    "user" => Message::user(content),
                    "assistant" => Message::assistant(content),
                    "system" => Message::system(content),
                    _ => Message::user(content),
                })
            })
            .collect(),
        None => {
            return Err(rusty_mor_staked_inference_sdk::access::openai_bad_request(
                "messages is a required field",
                Some("messages"),
            ))
        }
    };

    let trace_id = ulid::Ulid::new().to_string();

    let request = ChatRequest {
        model: model.clone(),
        messages,
        max_tokens: Some(max_tokens),
        ..Default::default()
    };

    // Audit log
    rusty_mor_staked_inference_sdk::access::audit_log(
        &auth.0,
        "POST",
        "/v1/chat/completions",
        &format!("model={}", model),
    );

    let model_id = client.resolve_model_id(&request.model).await;
    let pre_session_info = {
        let pool = client.session_manager.pool().await;
        pool.sessions
            .get(&model_id)
            .and_then(|sessions| sessions.iter().rev().find(|s| !s.is_expired()))
            .map(|s| (s.id.clone(), s.provider.clone(), s.stake_amount.clone()))
    };

    let start = std::time::Instant::now();
    match client.chat(request, Some(trace_id.clone())).await {
        Ok(response) => {
            let latency_ms = start.elapsed().as_millis() as u64;
            let mut json = serde_json::to_value(response).unwrap();
            let wallet_addr = std::env::var("MORPHEUS_WALLET_ADDRESS").unwrap_or_default();

            if let Some((ref sid, ref provider, ref stake)) = pre_session_info {
                let stake_mor = stake.parse::<u128>().unwrap_or(0) as f64 / 1e18;
                json.as_object_mut().unwrap().insert(
                    "_pistachio".to_string(),
                    serde_json::json!({
                        "session_id": sid,
                        "provider": provider,
                        "stake_mor": format!("{:.4}", stake_mor),
                        "model": &model,
                        "wallet": &wallet_addr,
                        "trace_id": &trace_id,
                        "latency_ms": latency_ms,
                    }),
                );
            } else {
                json.as_object_mut().unwrap().insert(
                    "_pistachio".to_string(),
                    serde_json::json!({
                        "trace_id": &trace_id,
                        "model": &model,
                        "wallet": &wallet_addr,
                        "latency_ms": latency_ms,
                    }),
                );
            }

            // Sign provenance receipt (row-level, same as serve mode).
            // Only compiled in when the `provenance` feature is enabled.
            #[cfg(feature = "provenance")]
            if let Some(keypair) =
                rusty_mor_staked_inference_sdk::signer::get_or_create_signer()
            {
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
                        "model": &model,
                        "wallet": &wallet_addr,
                        "messages": &body["messages"],
                        "max_tokens": max_tokens,
                        "mode": "gateway",
                    }))
                    .and_then(|b| {
                        b.outputs(&serde_json::json!({
                            "content": response_content,
                            "usage": usage,
                            "latency_ms": latency_ms,
                        }))
                    })
                    .map(|b| b.duration_ms(latency_ms))
                    .and_then(|b| {
                        b.metadata(&serde_json::json!({
                            "_meta": {
                                "protocol": "drm3-provenance-v1",
                                "service": "pistachio",
                                "mode": "gateway",
                                "session_id": pre_session_info.as_ref().map(|s| &s.0),
                                "provider": pre_session_info.as_ref().map(|s| &s.1),
                                "attestation": "This inference request and response were signed with Ed25519 by the Pistachio Gateway. The signed_inputs contains the user prompt, signed_outputs contains the model response."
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
                        tracing::debug!("Gateway provenance sign skipped: {}", e);
                    }
                }
            }

            Ok(Json(json))
        }
        Err(e) => Err(rusty_mor_staked_inference_sdk::access::sdk_error_to_response(&e)),
    }
}

// Anthropic Messages API
pub(super) async fn gw_anthropic_messages(
    auth: rusty_mor_staked_inference_sdk::access::Authenticated,
    State(client): State<Arc<MorpheusClient>>,
    Json(body): Json<rusty_mor_staked_inference_sdk::anthropic::AnthropicRequest>,
) -> Result<
    Json<rusty_mor_staked_inference_sdk::anthropic::AnthropicResponse>,
    (StatusCode, Json<serde_json::Value>),
> {
    use rusty_mor_staked_inference_sdk::anthropic;

    let trace_id = ulid::Ulid::new().to_string();
    let request = anthropic::from_anthropic(body);

    rusty_mor_staked_inference_sdk::access::audit_log(
        &auth.0,
        "POST",
        "/v1/messages",
        &format!("model={}", request.model),
    );

    match client.chat(request, Some(trace_id.clone())).await {
        Ok(response) => Ok(Json(anthropic::to_anthropic(response))),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "type": "error",
                "error": {
                    "type": e.code,
                    "message": e.message
                }
            })),
        )),
    }
}

// Auth info
pub(super) async fn gw_auth_me(
    auth: rusty_mor_staked_inference_sdk::access::Authenticated,
) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "name": auth.0.name,
        "role": auth.0.role,
        "source": auth.0.source,
    }))
}
