//! Non-streaming chat completion handler and model-exclusion check.

use std::sync::Arc;

use crate::{ChatRequest, Message, MorpheusClient};
use axum::http::StatusCode;
use axum::Extension;
use axum::Json;
use futures::FutureExt;

use super::helpers::require_wallet;
use super::inference_lane::{try_acquire_lane_quota, KeyLaneTracker};
use crate::template_store::TemplateStore;

pub(crate) fn check_model_excluded(
    store: &Option<Extension<Arc<TemplateStore>>>,
    model: &str,
) -> Option<(StatusCode, Json<serde_json::Value>)> {
    let Extension(store) = store.as_ref()?;
    let json = store.get_pref("excluded_models").ok()??;
    let list: Vec<String> = serde_json::from_str(&json).ok()?;
    if list.iter().any(|m| m.eq_ignore_ascii_case(model)) {
        Some((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": {
                    "message": format!("Model '{}' is excluded. Remove it from Settings > Excluded Models to re-enable.", model),
                    "type": "model_excluded",
                    "param": "model",
                    "code": "model_excluded",
                }
            })),
        ))
    } else {
        None
    }
}

/// Non-streaming chat completions
#[allow(clippy::too_many_arguments)]
pub(super) async fn chat_completions_json(
    auth: crate::access::Authenticated,
    keystore: Option<axum::Extension<Arc<crate::keystore::KeyStore>>>,
    template_store: &Option<Extension<Arc<TemplateStore>>>,
    claim_store: Option<axum::Extension<Arc<crate::session::claims::ClaimStore>>>,
    lane_tracker: Arc<KeyLaneTracker>,
    client: Arc<MorpheusClient>,
    body: serde_json::Value,
    usage_source: &str,
    run_id: Option<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let _key_lane = try_acquire_lane_quota(&lane_tracker, &auth.0).await?;

    require_wallet(&client)?;

    // Generate trace ID for request correlation (ULID is time-sortable and URL-safe)
    let trace_id = ulid::Ulid::new().to_string();

    let model = body["model"]
        .as_str()
        .unwrap_or("llama-3.3-70b")
        .to_string();

    if let Some(err) = check_model_excluded(template_store, &model) {
        return Err(err);
    }

    // Check model restrictions
    if let Some(ref allowed) = auth.0.allowed_models {
        if !allowed.iter().any(|m| m.eq_ignore_ascii_case(&model)) {
            return Err(crate::access::openai_bad_request(
                &format!("Model '{}' is not allowed for this API key", model),
                Some("model"),
            ));
        }
    }

    let messages = body["messages"].as_array();
    let mut max_tokens = body["max_tokens"].as_u64().unwrap_or(32768) as u32;

    // Enforce per-key max_tokens limit
    if let Some(limit) = auth.0.max_tokens_per_request {
        if (max_tokens as i64) > limit {
            max_tokens = limit as u32;
        }
    }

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
            return Err(crate::access::openai_bad_request(
                "messages is a required field",
                Some("messages"),
            ))
        }
    };

    let session_id = body["session_id"].as_str().map(String::from);
    let model_for_logging = model.clone();
    let request = ChatRequest {
        model,
        messages,
        max_tokens: Some(max_tokens),
        session_id,
        ..Default::default()
    };

    // Get lane/session info before chat for metadata
    let model_id = client.resolve_model_id(&request.model).await;
    let pre_session_info = {
        let pool = client.session_manager.pool().await;
        pool.sessions
            .get(&model_id)
            .and_then(|sessions| sessions.iter().rev().find(|s| !s.is_expired()))
            .map(|s| (s.id.clone(), s.provider.clone(), s.stake_amount.clone()))
    };

    // Check if caller has a session claim for this model — bypass lane-busy
    let caller_claim = if let Some(axum::Extension(ref cs)) = claim_store {
        let api_key = auth.0.key_id.clone().unwrap_or_default();
        cs.get_by_key_and_model(&api_key, &model_id)
            .await
            .ok()
            .flatten()
    } else {
        None
    };

    const REQUEST_TIMEOUT_SECS: u64 = 120;
    let start = std::time::Instant::now();
    let result = match std::panic::AssertUnwindSafe(tokio::time::timeout(
        std::time::Duration::from_secs(REQUEST_TIMEOUT_SECS),
        crate::inference::chat_with_claim(
            &client,
            request,
            Some(trace_id.clone()),
            usage_source.to_string(),
            run_id.clone(),
            caller_claim,
        ),
    ))
    .catch_unwind()
    .await
    {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err(crate::Error::sdk(
            "request_timeout",
            format!(
                "Timed out after {}s. Provider did not respond. Try a different model.",
                REQUEST_TIMEOUT_SECS
            ),
        )),
        Err(panic_info) => {
            let panic_msg = if let Some(s) = panic_info.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = panic_info.downcast_ref::<String>() {
                s.clone()
            } else {
                "unknown panic".to_string()
            };
            tracing::error!(
                trace_id = %trace_id,
                panic = %panic_msg,
                "Panic caught in inference handler"
            );
            Err(crate::Error::sdk(
                "internal_error",
                format!("Internal error during inference: {}. Check trace {} in Activity Log for details.", &panic_msg[..panic_msg.len().min(100)], &trace_id),
            ))
        }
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
            Some(usage_source),
        );
    }

    super::inference_response::build_chat_response(
        result,
        &client,
        pre_session_info,
        &model_for_logging,
        &trace_id,
        latency_ms,
        &body,
        max_tokens,
    )
}
