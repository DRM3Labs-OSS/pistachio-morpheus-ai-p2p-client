mod retry;

use super::phases;
use super::types::*;
use crate::error::{Error, Result};
use crate::session::{InFlightGuard, SessionReleaseGuard};
use crate::MorpheusClient;

use retry::thinking_retry;

pub async fn chat(
    client: &MorpheusClient,
    request: ChatRequest,
    trace_id: Option<String>,
) -> Result<ChatResponse> {
    chat_with_source(client, request, trace_id, "chat".to_string(), None).await
}

pub async fn chat_with_source(
    client: &MorpheusClient,
    request: ChatRequest,
    trace_id: Option<String>,
    source: String,
    run_id: Option<String>,
) -> Result<ChatResponse> {
    chat_with_claim(client, request, trace_id, source, run_id, None).await
}

#[allow(unused_assignments)]
pub async fn chat_with_claim(
    client: &MorpheusClient,
    request: ChatRequest,
    trace_id: Option<String>,
    source: String,
    run_id: Option<String>,
    claim: Option<crate::session::claims::Claim>,
) -> Result<ChatResponse> {
    let mut step = InferenceStep::SelectSession;

    let sr = phases::setup::setup(client, &request, trace_id.as_deref()).await;

    step = InferenceStep::ClaimLane;
    let has_claim = claim.is_some();
    let (model_id, _lane_guard) = phases::claim::claim_lane(
        client,
        &sr.model_name,
        sr.model_id,
        has_claim,
        claim.as_ref(),
        sr.start_time,
        &source,
        &run_id,
        &trace_id,
    )
    .await?;

    let mut request = request;
    let built = phases::request::build_request_json(&mut request)?;
    let request_json = built.json;
    let original_max_tokens = built.original_max_tokens;
    let full_json_len = built.full_json_len;

    let model_name_web = if sr.model_name.ends_with(":web") {
        sr.model_name.to_string()
    } else {
        format!("{}:web", sr.model_name)
    };
    let model_id_web = crate::model_name_to_id(&model_name_web);
    let model_id_web_hex = format!("0x{}", hex::encode(model_id_web));
    let model_name_base = sr.model_name.trim_end_matches(":web");
    let model_id_base = crate::model_name_to_id(model_name_base);
    let model_id_base_hex = format!("0x{}", hex::encode(model_id_base));

    step = InferenceStep::SelectSession;
    let (session_id, provider_addr, bid_id, stake) =
        if claim.is_some() || request.session_id.is_some() {
            let target_id = claim
                .as_ref()
                .map(|c| c.session_id.as_str())
                .or(request.session_id.as_deref())
                .unwrap();
            let pool = client.session_manager.pool().await;
            match pool.sessions.values().flatten().find(|s| s.id == target_id) {
                Some(s) => (
                    s.id.clone(),
                    s.provider.clone(),
                    s.bid_id.clone(),
                    s.stake_amount.clone(),
                ),
                None => {
                    return Err(Error::sdk(
                        "session_not_found",
                        format!(
                            "Session {} not in pool",
                            &target_id[..12.min(target_id.len())]
                        ),
                    ))
                }
            }
        } else {
            phases::select::select_session(
                client,
                &model_id,
                &model_id_web_hex,
                &model_id_base_hex,
                &sr.model_name,
                model_name_base,
                None,
            )
            .await?
        };

    if !client.inflight.try_acquire(&session_id).await {
        return Err(Error::sdk(
            "session_busy",
            "Session is currently processing another request",
        ));
    }
    let mut _inflight_guard =
        InFlightGuard::new(std::sync::Arc::clone(&client.inflight), session_id.clone());

    let mut session_guard =
        SessionReleaseGuard::new(client.session_manager.clone(), session_id.clone());

    tracing::debug!(
        "Session {} -> provider {}",
        &session_id[..12.min(session_id.len())],
        &provider_addr[..provider_addr.len().min(20)]
    );

    step = InferenceStep::InitProvider;
    let provider_start = std::time::Instant::now();

    step = InferenceStep::SendPrompt;
    let send_result = match phases::send::send_to_provider(
        client,
        &session_id,
        &provider_addr,
        &bid_id,
        &stake,
        &sr.model_name,
        &request_json,
        trace_id.as_deref(),
        request.direct,
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            step = InferenceStep::Failed;
            let err_msg = e.to_string();
            phases::record::record_failure(
                client,
                &sr.model_name,
                &session_id,
                &provider_addr,
                sr.start_time,
                &err_msg,
                &source,
                &run_id,
                step,
            )
            .await;
            tracing::warn!(
                "Failed for session {}: {}",
                &session_id[..12.min(session_id.len())],
                err_msg
            );
            _inflight_guard.release().await;
            session_guard.release().await;
            if err_msg.contains("invalid signature")
                && full_json_len > phases::request::MAX_CONVERSATION_BYTES_HALF
            {
                return Err(Error::sdk(
                    "payload_too_large",
                    format!(
                        "Message payload ({} bytes) exceeded the provider limit.",
                        full_json_len
                    ),
                ));
            }
            return Err(e);
        }
    };

    let provider_duration = provider_start.elapsed();

    step = InferenceStep::ParseResponse;
    let parsed = phases::response::parse_response(
        send_result.response_json,
        original_max_tokens,
        &session_id,
    );
    let response = match parsed {
        Ok(p) => {
            if p.needs_thinking_retry {
                let retry_response = thinking_retry(
                    client,
                    &send_result.provider_addr,
                    &session_id,
                    &send_result.bid_id,
                    &stake,
                    &request_json,
                    p.retry_tokens,
                )
                .await;
                retry_response.unwrap_or(p.response)
            } else {
                p.response
            }
        }
        Err(e) => {
            _inflight_guard.release().await;
            session_guard.release().await;
            return Err(e);
        }
    };

    step = InferenceStep::Complete;
    _inflight_guard.release().await;
    session_guard.release().await;

    phases::record::record_success(
        client,
        &sr.model_name,
        &session_id,
        &send_result.provider_addr,
        provider_duration,
        sr.start_time.elapsed(),
        &response,
        &source,
        &run_id,
        trace_id,
        step,
    )
    .await;

    Ok(response)
}
