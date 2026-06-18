use std::convert::Infallible;
use std::sync::Arc;

use crate::inference::chat_stream;
use crate::{ChatRequest, Message, MorpheusClient};
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use axum::Json;
use futures::stream::StreamExt;

use super::helpers::require_wallet;
use super::inference::{check_model_excluded, try_acquire_lane_quota, KeyLaneTracker};
use crate::template_store::TemplateStore;
use axum::Extension;

pub(crate) async fn chat_completions_stream(
    auth: crate::access::Authenticated,
    _keystore: Option<axum::Extension<Arc<crate::keystore::KeyStore>>>,
    template_store: &Option<Extension<Arc<TemplateStore>>>,
    lane_tracker: Arc<KeyLaneTracker>,
    client: Arc<MorpheusClient>,
    body: serde_json::Value,
    _usage_source: &str,
) -> Result<
    Sse<impl futures::Stream<Item = Result<Event, Infallible>>>,
    (StatusCode, Json<serde_json::Value>),
> {
    let _key_lane = try_acquire_lane_quota(&lane_tracker, &auth.0).await?;
    require_wallet(&client)?;

    let model = body["model"]
        .as_str()
        .unwrap_or("llama-3.3-70b")
        .to_string();

    if let Some(err) = check_model_excluded(template_store, &model) {
        return Err(err);
    }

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
    if let Some(limit) = auth.0.max_tokens_per_request {
        if (max_tokens as i64) > limit {
            max_tokens = limit as u32;
        }
    }

    let messages: Vec<Message> = match messages {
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

    let trace_id = ulid::Ulid::new().to_string();
    let request = ChatRequest {
        model,
        messages,
        max_tokens: Some(max_tokens),
        ..Default::default()
    };

    const STREAM_TIMEOUT_SECS: u64 = 540;
    let (chunk_stream, pistachio_meta) = match tokio::time::timeout(
        std::time::Duration::from_secs(STREAM_TIMEOUT_SECS),
        chat_stream(&client, request, Some(trace_id)),
    )
    .await
    {
        Ok(r) => {
            r.map_err(|e| crate::access::sdk_error_to_response(&e))?
        }
        Err(_) => {
            return Err(crate::access::openai_bad_request(
                &format!("Request timed out after {}s — provider did not respond. You are still charged for this session time. Try a different model.", STREAM_TIMEOUT_SECS),
                None,
            ))
        }
    };

    let sse_stream = chunk_stream
        .map(|result| -> Result<Event, Infallible> {
            match result {
                Ok(chunk) => {
                    let json = serde_json::to_string(&chunk).unwrap_or_default();
                    Ok(Event::default().data(json))
                }
                Err(e) => {
                    let err_json = serde_json::json!({
                        "error": { "message": e.to_string(), "type": "server_error" }
                    });
                    Ok(Event::default().data(serde_json::to_string(&err_json).unwrap_or_default()))
                }
            }
        })
        .chain(futures::stream::once(async move {
            let meta_json = serde_json::to_string(&pistachio_meta).unwrap_or_default();
            Ok::<Event, Infallible>(Event::default().data(meta_json))
        }))
        .chain(futures::stream::once(async {
            Ok::<Event, Infallible>(Event::default().data("[DONE]"))
        }));

    Ok(Sse::new(sse_stream))
}
