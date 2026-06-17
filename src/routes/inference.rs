//! Chat completion and Anthropic Messages API route handlers.

use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;

use crate::template_store::TemplateStore;
use axum::Extension;

pub use super::inference_anthropic::anthropic_messages;
pub use super::inference_lane::{KeyLaneGuard, KeyLaneTracker};
pub(crate) use super::inference_json::check_model_excluded;
pub(crate) use super::inference_lane::try_acquire_lane_quota;

use super::inference_json::chat_completions_json;

/// POST /inference/v1/chat/completions — OpenAI-compatible chat (streaming + non-streaming)
#[allow(clippy::too_many_arguments)]
pub async fn chat_completions(
    headers: axum::http::HeaderMap,
    auth: crate::access::Authenticated,
    keystore: Option<axum::Extension<Arc<crate::keystore::KeyStore>>>,
    template_store: Option<Extension<Arc<TemplateStore>>>,
    claim_store: Option<axum::Extension<Arc<crate::session::claims::ClaimStore>>>,
    axum::Extension(lane_tracker): axum::Extension<Arc<KeyLaneTracker>>,
    State(client): State<Arc<MorpheusClient>>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let usage_source = headers
        .get("x-pistachio-source")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("chat")
        .to_string();
    let run_id = headers
        .get("x-pistachio-run-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let is_stream = body["stream"].as_bool().unwrap_or(false);
    if is_stream {
        match super::inference_stream::chat_completions_stream(
            auth,
            keystore,
            &template_store,
            lane_tracker,
            client,
            body,
            &usage_source,
        )
        .await
        {
            Ok(sse) => sse.into_response(),
            Err((status, json)) => (status, json).into_response(),
        }
    } else {
        match chat_completions_json(
            auth,
            keystore,
            &template_store,
            claim_store,
            lane_tracker,
            client,
            body,
            &usage_source,
            run_id,
        )
        .await
        {
            Ok(json) => json.into_response(),
            Err((status, json)) => (status, json).into_response(),
        }
    }
}
