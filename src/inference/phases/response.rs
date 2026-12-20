use crate::error::{Error, Result};
use crate::inference::types::*;

pub(crate) struct ParsedResponse {
    pub response: ChatResponse,
    pub needs_thinking_retry: bool,
    pub retry_tokens: i64,
}

pub(crate) fn parse_response(
    response_json: serde_json::Value,
    original_max_tokens: i64,
    session_id: &str,
) -> Result<ParsedResponse> {
    let response: ChatResponse = match serde_json::from_value(response_json.clone()) {
        Ok(r) => r,
        Err(e) => {
            if let Some(pme) = response_json.get("providerModelError") {
                let provider_msg = pme
                    .pointer("/error/message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown error");
                let code = pme
                    .pointer("/error/code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                tracing::warn!(
                    "Provider model error ({}): {}",
                    code,
                    &provider_msg[..provider_msg.len().min(200)]
                );
                let clean_msg = provider_msg.split(" - ").last().unwrap_or(provider_msg);
                let short = if clean_msg.len() > 120 {
                    format!("{}...", &clean_msg[..120])
                } else {
                    clean_msg.to_string()
                };
                return Err(Error::sdk(
                    "provider_model_error",
                    format!("The provider can't serve this model right now: {}", short),
                ));
            }

            let raw_preview = serde_json::to_string(&response_json)
                .unwrap_or_default()
                .chars()
                .take(500)
                .collect::<String>();
            tracing::warn!(
                "Parse failed for session {}: {} — raw: {}",
                &session_id[..12.min(session_id.len())],
                e,
                raw_preview
            );
            return Err(Error::sdk(
                "parse_error",
                format!("Failed to parse response: {} - raw: {}", e, raw_preview),
            ));
        }
    };

    let content_is_empty = response
        .choices
        .first()
        .map(|c| c.message.content.trim().is_empty() && !c.message.has_media())
        .unwrap_or(true);

    let needs_thinking_retry =
        content_is_empty && response.usage.completion_tokens > 0 && original_max_tokens < 4096;

    let retry_tokens = if needs_thinking_retry {
        let t = (original_max_tokens * 4).max(2000).min(4096);
        tracing::warn!(
            "Thinking model returned {} completion tokens but empty content (max_tokens was {}). Retrying with max_tokens={}.",
            response.usage.completion_tokens,
            original_max_tokens,
            t,
        );
        t
    } else {
        0
    };

    Ok(ParsedResponse {
        response,
        needs_thinking_retry,
        retry_tokens,
    })
}
