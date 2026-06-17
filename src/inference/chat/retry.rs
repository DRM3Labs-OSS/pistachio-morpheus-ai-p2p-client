//! Thinking-model retry: re-prompt with a larger token budget when the first
//! response was all reasoning and no content.

use super::ChatResponse;
use crate::MorpheusClient;

pub(super) async fn thinking_retry(
    client: &MorpheusClient,
    provider_addr: &str,
    session_id: &str,
    bid_id: &str,
    stake: &str,
    request_json: &serde_json::Value,
    retry_tokens: i64,
) -> Option<ChatResponse> {
    let user_address = client.wallet.address();
    let mut retry_request = request_json.clone();
    if let Some(obj) = retry_request.as_object_mut() {
        obj.insert("max_tokens".to_string(), serde_json::json!(retry_tokens));
    }

    let retry_json = client
        .provider_client
        .initiate_and_prompt(
            provider_addr,
            user_address,
            session_id,
            bid_id,
            stake,
            &retry_request,
        )
        .await
        .ok()?;

    let retry_response: ChatResponse = serde_json::from_value(retry_json).ok()?;
    let retry_has_content = retry_response
        .choices
        .first()
        .map(|c| !c.message.content.trim().is_empty())
        .unwrap_or(false);
    if retry_has_content {
        tracing::info!(
            "Thinking model retry succeeded with max_tokens={}",
            retry_tokens
        );
        Some(retry_response)
    } else {
        None
    }
}
