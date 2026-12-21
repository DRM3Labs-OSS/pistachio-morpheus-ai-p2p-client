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

    let est_prompt_tokens = ((request
        .messages
        .iter()
        .map(|m| m.content.len())
        .sum::<usize>()
        / 4)
    .max(1)) as u32;
    let mut request = request;
    let built = super::phases::request::build_request_json(&mut request)?;
    let base_request_json = built.json;

    // Pre-first-token failover across up to 3 sibling staked lanes:
    // If a provider refuses the connection, fails ECIES handshake, closes empty,
    // or stalls before the very first token, release that lane, penalize its
    // reputation, and transparently retry on another healthy staked lane before
    // emitting any SSE bytes to the client.
    const MAX_STREAM_FAILOVER_ATTEMPTS: usize = 3;
    let first_token_timeout_secs: u64 = std::env::var("PISTACHIO_FIRST_TOKEN_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&s| s >= 5)
        .unwrap_or(60);

    let mut tried_sessions: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut last_error: Option<Error> = None;
    let mut failover_count: usize = 0;

    let mut winning_lane = None;
    for attempt in 0..MAX_STREAM_FAILOVER_ATTEMPTS {
        let picked = {
            let inflight_snap = client.inflight.snapshot().await;
            let mut pool = client.session_manager.pool_mut().await;
            let found = pool.sessions.get_mut(&model_id).and_then(|sessions| {
                // Pick the highest-reputation idle non-expired lane not yet tried.
                sessions
                    .iter_mut()
                    .filter(|s| {
                        !s.in_use
                            && !s.is_expired()
                            && !inflight_snap.contains(&s.id)
                            && !tried_sessions.contains(&s.id)
                    })
                    .max_by(|a, b| {
                        let sa = crate::provider_reputation::score_for(&a.provider);
                        let sb = crate::provider_reputation::score_for(&b.provider);
                        sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
                    })
            });
            if let Some(s) = found {
                s.in_use = true;
                Some((
                    s.id.clone(),
                    s.provider.clone(),
                    s.bid_id.clone(),
                    s.stake_amount.clone(),
                ))
            } else {
                None
            }
        };

        let Some((session_id, provider_addr, bid_id, stake)) = picked else {
            break;
        };

        let mut session_guard =
            SessionReleaseGuard::new(Arc::clone(&client.session_manager), session_id.clone());

        if !client.inflight.try_acquire(&session_id).await {
            tried_sessions.insert(session_id);
            session_guard.release().await;
            continue;
        }
        let mut inflight_guard =
            InFlightGuard::new(Arc::clone(&client.inflight), session_id.clone());

        let prompt_model_name = super::provider_quirks::fix_model_name(&model_name, &provider_addr);
        let mut request_json = base_request_json.clone();
        if let Some(obj) = request_json.as_object_mut() {
            obj.insert(
                "model".to_string(),
                serde_json::Value::String(prompt_model_name),
            );
            // The provider MUST stream for this path to be token-live.
            obj.insert("stream".to_string(), serde_json::Value::Bool(true));
        }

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
                tracing::warn!(
                    "Stream attempt {}/{} connect failed on provider {} ({}): {}",
                    attempt + 1,
                    MAX_STREAM_FAILOVER_ATTEMPTS,
                    &provider_addr[..provider_addr.len().min(18)],
                    &session_id[..session_id.len().min(12)],
                    e
                );
                provider_client.record_failure(&provider_addr).await;
                crate::provider_reputation::record_stream_failure(&provider_addr);
                tried_sessions.insert(session_id);
                inflight_guard.release().await;
                session_guard.release().await;
                last_error = Some(e);
                failover_count += 1;
                continue;
            }
        };

        // Wait for the first chunk before committing to the SSE response so a
        // stalled or immediately failing provider can transparently fail over.
        let first_chunk = match tokio::time::timeout(
            std::time::Duration::from_secs(first_token_timeout_secs),
            rx.recv(),
        )
        .await
        {
            Ok(Some(Ok(chunk))) => chunk,
            Ok(Some(Err(e))) => {
                tracing::warn!(
                    "Stream attempt {}/{} pre-first-token error on provider {}: {}",
                    attempt + 1,
                    MAX_STREAM_FAILOVER_ATTEMPTS,
                    &provider_addr[..provider_addr.len().min(18)],
                    e
                );
                provider_client.record_failure(&provider_addr).await;
                crate::provider_reputation::record_stream_failure(&provider_addr);
                tried_sessions.insert(session_id);
                inflight_guard.release().await;
                session_guard.release().await;
                last_error = Some(e);
                failover_count += 1;
                continue;
            }
            Ok(None) => {
                let err = Error::sdk(
                    "stream_empty",
                    "Provider closed the stream without sending any chunks",
                );
                tracing::warn!(
                    "Stream attempt {}/{} closed empty on provider {}",
                    attempt + 1,
                    MAX_STREAM_FAILOVER_ATTEMPTS,
                    &provider_addr[..provider_addr.len().min(18)]
                );
                provider_client.record_failure(&provider_addr).await;
                crate::provider_reputation::record_stream_failure(&provider_addr);
                tried_sessions.insert(session_id);
                inflight_guard.release().await;
                session_guard.release().await;
                last_error = Some(err);
                failover_count += 1;
                continue;
            }
            Err(_) => {
                let err = Error::sdk(
                    "first_token_timeout",
                    format!(
                        "Provider did not emit first token within {}s",
                        first_token_timeout_secs
                    ),
                );
                tracing::warn!(
                    "Stream attempt {}/{} timed out waiting for first token on provider {}",
                    attempt + 1,
                    MAX_STREAM_FAILOVER_ATTEMPTS,
                    &provider_addr[..provider_addr.len().min(18)]
                );
                provider_client.record_failure(&provider_addr).await;
                crate::provider_reputation::record_stream_failure(&provider_addr);
                tried_sessions.insert(session_id);
                inflight_guard.release().await;
                session_guard.release().await;
                last_error = Some(err);
                failover_count += 1;
                continue;
            }
        };

        let ttft_ms = provider_start.elapsed().as_millis() as f64;
        winning_lane = Some((
            session_id,
            provider_addr,
            stake,
            session_guard,
            inflight_guard,
            provider_start,
            ttft_ms,
            first_chunk,
            rx,
        ));
        break;
    }

    let Some((
        session_id,
        provider_addr,
        stake,
        mut session_guard,
        mut _inflight_guard,
        provider_start,
        ttft_ms,
        first_chunk,
        mut rx,
    )) = winning_lane
    else {
        lane_guard.release().await;
        return Err(last_error.unwrap_or_else(|| {
            Error::sdk(
                "no_session",
                format!(
                    "No active session for model {} (all lanes busy)",
                    model_name
                ),
            )
        }));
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
            "ttft_ms": ttft_ms as u64,
            "failover_attempts": failover_count,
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
        let mut pending_first: Option<serde_json::Value> = Some(first_chunk);

        loop {
            let item = if let Some(first) = pending_first.take() {
                Ok(first)
            } else {
                match rx.recv().await {
                    Some(it) => it,
                    None => break,
                }
            };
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
                    crate::provider_reputation::record_stream_failure(&provider_addr);
                    lane_guard.release().await;
                    _inflight_guard.release().await;
                    session_guard.release().await;
                    Err(e)?;
                }
            }
        }

        if !got_any {
            provider_client.record_failure(&provider_addr).await;
            crate::provider_reputation::record_stream_failure(&provider_addr);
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
        let est_tps = if provider_duration.as_secs_f64() > 0.0 {
            est_completion_tokens as f64 / provider_duration.as_secs_f64()
        } else {
            0.0
        };
        crate::provider_reputation::record_stream_success(&provider_addr, ttft_ms, est_tps);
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
