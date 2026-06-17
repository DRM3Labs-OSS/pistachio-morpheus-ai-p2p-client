//! Streaming chat completion path.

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

pub async fn chat_stream(
    client: &MorpheusClient,
    request: ChatRequest,
    trace_id: Option<String>,
) -> Result<(
    impl Stream<Item = Result<ChatChunk>> + Send,
    serde_json::Value,
)> {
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

    let lanes = client.lanes.clone();
    let model_id_for_release = model_id.clone();
    let provider_client = client.provider_client.clone();
    let wallet_address = client.wallet.address().to_string();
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

    if !client.inflight.try_acquire(&session_id).await {
        return Err(Error::sdk(
            "session_busy",
            "Session is currently processing another request",
        ));
    }
    let mut _inflight_guard = InFlightGuard::new(Arc::clone(&client.inflight), session_id.clone());

    let mut session_guard =
        SessionReleaseGuard::new(Arc::clone(&client.session_manager), session_id.clone());

    let prompt_model_name = super::provider_quirks::fix_model_name(&model_name, &provider_addr);
    let mut request = request;
    let built = super::phases::request::build_request_json(&mut request)?;
    let mut request_json = built.json;
    if let Some(obj) = request_json.as_object_mut() {
        obj.insert(
            "model".to_string(),
            serde_json::Value::String(prompt_model_name),
        );
    }

    // Call the provider OUTSIDE try_stream! so the await runs eagerly
    let provider_start = std::time::Instant::now();
    let response_json = match provider_client
        .initiate_and_prompt(
            &provider_addr,
            &wallet_address,
            &session_id,
            &bid_id,
            &stake,
            &request_json,
        )
        .await
    {
        Ok(json) => {
            provider_client.record_success(&provider_addr).await;
            json
        }
        Err(e) => {
            provider_client.record_failure(&provider_addr).await;
            _inflight_guard.release().await;
            session_guard.release().await;
            lanes.release(&model_id_for_release).await;
            return Err(e);
        }
    };
    let provider_duration = provider_start.elapsed();

    let raw_content = response_json["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string();

    let (thinking, content) = extract_thinking(&raw_content);
    let est_completion_tokens = (raw_content.len() as u32 / 4).max(1);

    // Telemetry
    let preview = if raw_content.chars().count() <= 120 {
        raw_content.trim().to_string()
    } else {
        let mut out: String = raw_content.trim().chars().take(117).collect();
        out.push('\u{2026}');
        out
    };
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
            "result_preview": preview,
            "finish_reason": "stop",
            "provider_ms": provider_duration.as_millis() as u64,
            "session": &session_id[..session_id.len().min(18)],
            "source": "chat_stream",
        }))
        .with_duration(provider_duration.as_millis() as u64),
        trace_id.clone(),
    )
    .await;

    record_stream_outcome(
        client,
        &session_id,
        &model_name,
        &provider_addr,
        est_completion_tokens,
        provider_duration,
        &trace_id,
    );

    let stake_mor = stake.parse::<u128>().unwrap_or(0) as f64 / 1e18;
    let pistachio_meta = serde_json::json!({
        "_pistachio": {
            "session_id": &session_id,
            "provider": &provider_addr,
            "stake_mor": format!("{:.4}", stake_mor),
            "model": &model_name,
            "wallet": &wallet_address,
            "trace_id": &trace_id,
            "latency_ms": provider_duration.as_millis() as u64,
        },
        "usage": {
            "prompt_tokens": 0,
            "completion_tokens": est_completion_tokens,
            "total_tokens": est_completion_tokens,
        },
    });

    // Now emit the pre-fetched response as SSE chunks
    let stream = try_stream! {
        let chat_id = format!("chatcmpl-{}", chrono::Utc::now().timestamp_millis());
        let created = chrono::Utc::now().timestamp() as u64;

        yield sse::role_chunk(&chat_id, created, &model_name);

        if let Some(think_text) = thinking {
            yield sse::thinking_chunk(&chat_id, created, &model_name, think_text);
        }

        if !content.is_empty() {
            yield sse::content_chunk(&chat_id, created, &model_name, content);
        }

        yield sse::stop_chunk(&chat_id, created, &model_name);

        lanes.release(&model_id_for_release).await;
        _inflight_guard.release().await;
        session_guard.release().await;
    };

    Ok((stream, pistachio_meta))
}
