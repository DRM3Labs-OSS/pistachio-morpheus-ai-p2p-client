//! Streaming chat completion path — token-live SSE.
//!
//! The provider is asked to stream (`stream:true` on the wire) and every
//! decrypted chunk is forwarded to the SSE caller as it arrives, the moment
//! the provider generates it. Before 2026-08-20 this path awaited the COMPLETE
//! response and then replayed it as chunks — "streaming" that delivered
//! nothing until the whole generation finished, and died at the request
//! timeout on long generations. Now time-to-first-token is real and the
//! rolling deadlines in the TCP layer keep multi-minute generations alive.
//!
//! The `_pistachio` metadata event is emitted by the route AFTER the chunk
//! stream completes, so it is returned as a shared handle the generator
//! updates with the real usage once the stream ends.

mod record;
mod setup;
mod sse;

use std::sync::Arc;

use super::types::*;
use crate::error::{Error, Result};
use crate::lane::ClaimResult;
use crate::logs::{self, LogCategory, LogEntry, LogLevel};
use crate::session::{InFlightGuard, SessionReleaseGuard};
use crate::MorpheusClient;
use futures::Stream;

use record::record_stream_outcome;
use setup::claim_lane_with_fallback;

/// Shared handle to the `_pistachio` metadata the route emits after the
/// stream. The generator fills in usage + latency at completion.
pub type StreamMeta = Arc<tokio::sync::Mutex<serde_json::Value>>;

pub async fn chat_stream(
    client: &MorpheusClient,
    request: ChatRequest,
    trace_id: Option<String>,
) -> Result<(impl Stream<Item = Result<ChatChunk>> + Send, StreamMeta)> {
    use async_stream::try_stream;

    let model_name = request.model.clone();
    let model_id = client.resolve_model_id(&model_name).await;

    let (model_id, claim_result) = claim_lane_with_fallback(client, &model_name, model_id).await;
    match claim_result {
        ClaimResult::Claimed {
            session_id: _,
            stats,
        } => {
            tracing::debug!(
                "Claimed lane for {} (stream): {}/{} active",
                model_name,
                stats.active,
                stats.max
            );
        }
        ClaimResult::NoOpenLane { error } => {
            return Err(error);
        }
    };

    let mut lane_guard = crate::lane::LaneGuard::new(&client.lanes, model_id.clone());
    let provider_client = client.provider_client.clone();
    let wallet_address = client.wallet.address().to_string();
    let metrics_store = client.metrics_store.clone();
    let telemetry = client.telemetry.clone();
    let health_store = client.health_store.clone();
    let (session_id, provider_addr, bid_id, stake) = {
        let inflight_snap = client.inflight.snapshot().await;
        let mut pool = client.session_manager.pool_mut().await;
        let found = pool.sessions.get_mut(&model_id).and_then(|sessions| {
            sessions
                .iter_mut()
                .rev()
                .find(|s| !s.in_use && !s.is_expired() && !inflight_snap.contains(&s.id))
        });
        if let Some(s) = found {
            s.in_use = true;
            (
                s.id.clone(),
                s.provider.clone(),
                s.bid_id.clone(),
                s.stake_amount.clone(),
            )
        } else {
            return Err(Error::sdk(
                "no_session",
                format!(
                    "No active session for model {} (all lanes busy)",
                    model_name
                ),
            ));
        }
    };

    let mut session_guard =
        SessionReleaseGuard::new(Arc::clone(&client.session_manager), session_id.clone());

    if !client.inflight.try_acquire(&session_id).await {
        return Err(Error::sdk(
            "session_busy",
            "Session is currently processing another request",
        ));
    }
    let mut _inflight_guard = InFlightGuard::new(Arc::clone(&client.inflight), session_id.clone());

    let est_prompt_tokens = ((request
        .messages
        .iter()
        .map(|m| m.content.len())
        .sum::<usize>()
        / 4)
    .max(1)) as u32;
    let prompt_model_name = super::provider_quirks::fix_model_name(&model_name, &provider_addr);
    let mut request = request;
    let built = super::phases::request::build_request_json(&mut request)?;
    let mut request_json = built.json;
    if let Some(obj) = request_json.as_object_mut() {
        obj.insert(
            "model".to_string(),
            serde_json::Value::String(prompt_model_name),
        );
        // The provider MUST stream for this path to be token-live.
        obj.insert("stream".to_string(), serde_json::Value::Bool(true));
    }

    // Connect + send eagerly so setup errors surface as a normal HTTP error
    // before any SSE bytes go out. Generation itself happens inside the
    // stream below, chunk by chunk.
    let provider_start = std::time::Instant::now();
    let mut rx = match provider_client
        .initiate_and_prompt_streaming(
            &provider_addr,
            &wallet_address,
            &session_id,
            &bid_id,
            &stake,
            &request_json,
        )
        .await
    {
        Ok(rx) => rx,
        Err(e) => {
            provider_client.record_failure(&provider_addr).await;
            _inflight_guard.release().await;
            session_guard.release().await;
            lane_guard.release().await;
            return Err(e);
        }
    };

    let stake_mor = stake.parse::<u128>().unwrap_or(0) as f64 / 1e18;
    let meta: StreamMeta = Arc::new(tokio::sync::Mutex::new(serde_json::json!({
        "_pistachio": {
            "session_id": &session_id,
            "provider": &provider_addr,
            "stake_mor": format!("{:.4}", stake_mor),
            "model": &model_name,
            "wallet": &wallet_address,
            "trace_id": &trace_id,
            "latency_ms": 0,
            "token_live": true,
        },
        "usage": {
            "prompt_tokens": 0,
            "completion_tokens": 0,
            "total_tokens": 0,
        },
    })));
    let meta_out = Arc::clone(&meta);

    let stream = try_stream! {
        let chat_id = format!("chatcmpl-{}", chrono::Utc::now().timestamp_millis());
        let created = chrono::Utc::now().timestamp() as u64;

        yield sse::role_chunk(&chat_id, created, &model_name);

        let mut content_chars: usize = 0;
        let mut thinking_chars: usize = 0;
        let mut finish: Option<String> = None;
        let mut usage_from_provider: Option<serde_json::Value> = None;
        let mut got_any = false;

        while let Some(item) = rx.recv().await {
            match item {
                Ok(chunk_json) => {
                    got_any = true;
                    if usage_from_provider.is_none() {
                        if let Some(u) = chunk_json.get("usage") {
                            if u.is_object() {
                                usage_from_provider = Some(u.clone());
                            }
                        }
                    }
                    let choice0 = chunk_json.get("choices").and_then(|c| c.get(0));
                    if let Some(fr) = choice0
                        .and_then(|c| c.get("finish_reason"))
                        .and_then(|v| v.as_str())
                    {
                        finish = Some(fr.to_string());
                    }

                    if let Some(delta) = choice0.and_then(|c| c.get("delta")) {
                        // Token-live delta from a streaming provider.
                        let content = delta
                            .get("content")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        let thinking = ["thinking", "reasoning", "reasoning_content"]
                            .iter()
                            .find_map(|k| delta.get(*k).and_then(|v| v.as_str()))
                            .map(|s| s.to_string());
                        let images = delta
                            .get("images")
                            .and_then(|v| v.as_array())
                            .filter(|a| !a.is_empty())
                            .cloned();
                        let videos = delta
                            .get("videos")
                            .and_then(|v| v.as_array())
                            .filter(|a| !a.is_empty())
                            .cloned();
                        if let Some(t) = thinking {
                            thinking_chars += t.len();
                            yield sse::thinking_chunk(&chat_id, created, &model_name, t);
                        }
                        if let Some(c) = content {
                            content_chars += c.len();
                            yield sse::content_chunk(&chat_id, created, &model_name, c);
                        }
                        if images.is_some() || videos.is_some() {
                            yield sse::media_chunk(&chat_id, created, &model_name, images, videos);
                        }
                    } else if let Some(message) = choice0.and_then(|c| c.get("message")) {
                        // Provider ignored stream:true and sent one complete
                        // response (the TCP layer's single-blob fallback).
                        // Emit it as one delta so the caller still gets SSE.
                        let raw = message
                            .get("content")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let images = message
                            .get("images")
                            .and_then(|v| v.as_array())
                            .filter(|a| !a.is_empty())
                            .cloned();
                        let videos = message
                            .get("videos")
                            .and_then(|v| v.as_array())
                            .filter(|a| !a.is_empty())
                            .cloned();
                        let (thinking, content) = extract_thinking(&raw);
                        content_chars += raw.len();
                        if let Some(think_text) = thinking {
                            thinking_chars += think_text.len();
                            yield sse::thinking_chunk(&chat_id, created, &model_name, think_text);
                        }
                        if !content.is_empty() {
                            yield sse::content_chunk(&chat_id, created, &model_name, content);
                        }
                        if images.is_some() || videos.is_some() {
                            yield sse::media_chunk(&chat_id, created, &model_name, images, videos);
                        }
                    }
                }
                Err(e) => {
                    provider_client.record_failure(&provider_addr).await;
                    lane_guard.release().await;
                    _inflight_guard.release().await;
                    session_guard.release().await;
                    Err(e)?;
                }
            }
        }

        if !got_any {
            provider_client.record_failure(&provider_addr).await;
            lane_guard.release().await;
            _inflight_guard.release().await;
            session_guard.release().await;
            Err(Error::sdk(
                "stream_empty",
                "Provider closed the stream without sending any chunks",
            ))?;
        }

        let provider_duration = provider_start.elapsed();
        provider_client.record_success(&provider_addr).await;

        let est_completion_tokens = (((content_chars + thinking_chars) / 4).max(1)) as u32;
        let finish_reason = finish.unwrap_or_else(|| "stop".to_string());

        logs::log_with_trace(
            LogEntry::new(
                LogLevel::Info,
                LogCategory::Inference,
                format!("Chat streamed: {}", model_name),
            )
            .with_data(serde_json::json!({
                "model": model_name,
                "provider": &provider_addr[..provider_addr.len().min(20)],
                "completion_tokens": est_completion_tokens,
                "finish_reason": &finish_reason,
                "provider_ms": provider_duration.as_millis() as u64,
                "session": &session_id[..session_id.len().min(18)],
                "source": "chat_stream",
                "token_live": true,
            }))
            .with_duration(provider_duration.as_millis() as u64),
            trace_id.clone(),
        )
        .await;

        record_stream_outcome(
            &metrics_store,
            &telemetry,
            &health_store,
            &session_id,
            &model_name,
            &provider_addr,
            est_completion_tokens,
            provider_duration,
            &trace_id,
            &finish_reason,
        );

        {
            let mut m = meta.lock().await;
            m["usage"] = usage_from_provider.unwrap_or_else(|| {
                serde_json::json!({
                    "prompt_tokens": est_prompt_tokens,
                    "completion_tokens": est_completion_tokens,
                    "total_tokens": est_prompt_tokens + est_completion_tokens,
                })
            });
            m["_pistachio"]["latency_ms"] =
                serde_json::json!(provider_duration.as_millis() as u64);
        }

        yield sse::finish_chunk(&chat_id, created, &model_name, &finish_reason);

        lane_guard.release().await;
        _inflight_guard.release().await;
        session_guard.release().await;
    };

    Ok((stream, meta_out))
}
