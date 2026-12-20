use std::convert::Infallible;
use std::sync::Arc;

use crate::inference::chat_stream;
use crate::MorpheusClient;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use axum::Json;
use futures::stream::StreamExt;

use super::helpers::require_wallet;
use super::inference::{check_model_excluded, try_acquire_lane_quota, KeyLaneTracker};
use crate::template_store::TemplateStore;

fn anthropic_error(
    status: StatusCode,
    err_type: &str,
    message: &str,
) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(serde_json::json!({
            "type": "error",
            "error": {
                "type": err_type,
                "message": message
            }
        })),
    )
}

fn map_stop_reason(reason: &str) -> &'static str {
    match reason {
        "length" => "max_tokens",
        "stop_sequence" => "stop_sequence",
        "tool_calls" | "tool_use" => "tool_use",
        _ => "end_turn",
    }
}

pub async fn anthropic_messages(
    auth: crate::access::Authenticated,
    keystore: Option<axum::Extension<Arc<crate::keystore::KeyStore>>>,
    template_store: Option<Extension<Arc<TemplateStore>>>,
    axum::Extension(lane_tracker): axum::Extension<Arc<KeyLaneTracker>>,
    State(client): State<Arc<MorpheusClient>>,
    Json(body): Json<crate::anthropic::AnthropicRequest>,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    let _key_lane = try_acquire_lane_quota(&lane_tracker, &auth.0).await?;
    require_wallet(&client)?;

    if let Some(err) = check_model_excluded(&template_store, &body.model) {
        return Err(err);
    }

    if let Some(ref allowed) = auth.0.allowed_models {
        if !allowed.iter().any(|m| m.eq_ignore_ascii_case(&body.model)) {
            return Err(anthropic_error(
                StatusCode::BAD_REQUEST,
                "invalid_request_error",
                &format!("Model '{}' is not allowed for this API key", body.model),
            ));
        }
    }

    use crate::anthropic;

    let is_stream = body.stream.unwrap_or(false);
    let trace_id = ulid::Ulid::new().to_string();
    let model_for_logging = body.model.clone();
    let mut request = anthropic::from_anthropic(body);

    if let Some(limit) = auth.0.max_tokens_per_request {
        if let Some(mt) = request.max_tokens {
            if (mt as i64) > limit {
                request.max_tokens = Some(limit as u32);
            }
        }
    }

    if is_stream {
        const STREAM_TIMEOUT_SECS: u64 = 540;
        let (chunk_stream, pistachio_meta) = match tokio::time::timeout(
            std::time::Duration::from_secs(STREAM_TIMEOUT_SECS),
            chat_stream(&client, request, Some(trace_id)),
        )
        .await
        {
            Ok(Ok(pair)) => pair,
            Ok(Err(e)) => {
                let status = crate::access::sdk_error_to_status(&e);
                return Err(anthropic_error(status, &e.code, &e.message));
            }
            Err(_) => {
                return Err(anthropic_error(
                    StatusCode::GATEWAY_TIMEOUT,
                    "request_timeout",
                    &format!(
                        "Request timed out after {}s. Provider did not respond. Try a different model.",
                        STREAM_TIMEOUT_SECS
                    ),
                ));
            }
        };

        let (_global_slot, _) = crate::serve::middleware::InferenceSlot::acquire();
        let msg_id = format!("msg_{}", ulid::Ulid::new());
        let model_name = model_for_logging.clone();

        // Emit Anthropic Messages SSE protocol events token-live:
        // message_start -> content_block_start/delta/stop (thinking and/or text)
        // -> message_delta -> message_stop.
        let sse_stream = async_stream::stream! {
            let _held_lane = _key_lane;
            let _held_slot = _global_slot;

            let start_payload = serde_json::json!({
                "type": "message_start",
                "message": {
                    "id": msg_id,
                    "type": "message",
                    "role": "assistant",
                    "content": [],
                    "model": model_name,
                    "stop_reason": serde_json::Value::Null,
                    "stop_sequence": serde_json::Value::Null,
                    "usage": {
                        "input_tokens": 0,
                        "output_tokens": 0
                    }
                }
            });
            yield Ok::<Event, Infallible>(
                Event::default()
                    .event("message_start")
                    .data(start_payload.to_string()),
            );

            // Track open content block: None | Some((index, "thinking" | "text"))
            let mut active_block: Option<(usize, &'static str)> = None;
            let mut next_index: usize = 0;
            let mut stop_reason: &'static str = "end_turn";

            futures::pin_mut!(chunk_stream);
            while let Some(item) = chunk_stream.next().await {
                match item {
                    Ok(chunk) => {
                        let Some(choice) = chunk.choices.first() else {
                            continue;
                        };
                        if let Some(ref fr) = choice.finish_reason {
                            stop_reason = map_stop_reason(fr);
                        }

                        if let Some(ref think_text) = choice.delta.thinking {
                            if !think_text.is_empty() {
                                if active_block.map(|(_, k)| k) != Some("thinking") {
                                    if let Some((prev_idx, _)) = active_block.take() {
                                        let stop_ev = serde_json::json!({
                                            "type": "content_block_stop",
                                            "index": prev_idx
                                        });
                                        yield Ok(Event::default()
                                            .event("content_block_stop")
                                            .data(stop_ev.to_string()));
                                    }
                                    let idx = next_index;
                                    next_index += 1;
                                    active_block = Some((idx, "thinking"));
                                    let start_ev = serde_json::json!({
                                        "type": "content_block_start",
                                        "index": idx,
                                        "content_block": {
                                            "type": "thinking",
                                            "thinking": ""
                                        }
                                    });
                                    yield Ok(Event::default()
                                        .event("content_block_start")
                                        .data(start_ev.to_string()));
                                }
                                if let Some((idx, _)) = active_block {
                                    let delta_ev = serde_json::json!({
                                        "type": "content_block_delta",
                                        "index": idx,
                                        "delta": {
                                            "type": "thinking_delta",
                                            "thinking": think_text
                                        }
                                    });
                                    yield Ok(Event::default()
                                        .event("content_block_delta")
                                        .data(delta_ev.to_string()));
                                }
                            }
                        }

                        if let Some(ref content_text) = choice.delta.content {
                            if !content_text.is_empty() {
                                if active_block.map(|(_, k)| k) != Some("text") {
                                    if let Some((prev_idx, _)) = active_block.take() {
                                        let stop_ev = serde_json::json!({
                                            "type": "content_block_stop",
                                            "index": prev_idx
                                        });
                                        yield Ok(Event::default()
                                            .event("content_block_stop")
                                            .data(stop_ev.to_string()));
                                    }
                                    let idx = next_index;
                                    next_index += 1;
                                    active_block = Some((idx, "text"));
                                    let start_ev = serde_json::json!({
                                        "type": "content_block_start",
                                        "index": idx,
                                        "content_block": {
                                            "type": "text",
                                            "text": ""
                                        }
                                    });
                                    yield Ok(Event::default()
                                        .event("content_block_start")
                                        .data(start_ev.to_string()));
                                }
                                if let Some((idx, _)) = active_block {
                                    let delta_ev = serde_json::json!({
                                        "type": "content_block_delta",
                                        "index": idx,
                                        "delta": {
                                            "type": "text_delta",
                                            "text": content_text
                                        }
                                    });
                                    yield Ok(Event::default()
                                        .event("content_block_delta")
                                        .data(delta_ev.to_string()));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let err_ev = serde_json::json!({
                            "type": "error",
                            "error": {
                                "type": e.code,
                                "message": e.message
                            }
                        });
                        yield Ok(Event::default().event("error").data(err_ev.to_string()));
                        return;
                    }
                }
            }

            if let Some((idx, _)) = active_block.take() {
                let stop_ev = serde_json::json!({
                    "type": "content_block_stop",
                    "index": idx
                });
                yield Ok(Event::default()
                    .event("content_block_stop")
                    .data(stop_ev.to_string()));
            }

            let output_tokens = {
                let m = pistachio_meta.lock().await;
                m["usage"]["completion_tokens"].as_u64().unwrap_or(0)
            };

            let msg_delta = serde_json::json!({
                "type": "message_delta",
                "delta": {
                    "stop_reason": stop_reason,
                    "stop_sequence": serde_json::Value::Null
                },
                "usage": {
                    "output_tokens": output_tokens
                }
            });
            yield Ok(Event::default()
                .event("message_delta")
                .data(msg_delta.to_string()));

            let msg_stop = serde_json::json!({ "type": "message_stop" });
            yield Ok(Event::default()
                .event("message_stop")
                .data(msg_stop.to_string()));
        };

        return Ok(Sse::new(sse_stream).into_response());
    }

    // Same backstop as the OpenAI route: the streaming transport polices
    // itself, this only catches a wedged pipeline. Tunable via
    // PISTACHIO_REQUEST_TIMEOUT_SECS.
    let request_timeout_secs: u64 = std::env::var("PISTACHIO_REQUEST_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(960);
    let start = std::time::Instant::now();
    let result = match tokio::time::timeout(
        std::time::Duration::from_secs(request_timeout_secs),
        client.chat(request, Some(trace_id.clone())),
    )
    .await
    {
        Ok(r) => r,
        Err(_) => Err(crate::Error::sdk(
            "request_timeout",
            "Request timed out. Provider did not respond. Try a different model.",
        )),
    };
    let latency_ms = start.elapsed().as_millis() as i64;

    if let Some(ref ks) = keystore {
        let key_id = auth.0.key_id.as_deref().unwrap_or("__local__");
        let (tokens, status_code) = match &result {
            Ok(ref resp) => (Some(resp.usage.total_tokens as i64), 200),
            Err(ref e) => (None, e.status.unwrap_or(500) as i32),
        };
        let _ = ks.log_usage(
            key_id,
            Some(&model_for_logging),
            tokens,
            Some(latency_ms),
            status_code,
            Some("anthropic"),
        );
    }

    match result {
        Ok(response) => {
            let anthropic_resp = anthropic::to_anthropic(response);
            let json = serde_json::to_value(&anthropic_resp).unwrap_or_default();
            Ok(Json(json).into_response())
        }
        Err(e) => {
            let status = crate::access::sdk_error_to_status(&e);
            Err(anthropic_error(status, &e.code, &e.message))
        }
    }
}
