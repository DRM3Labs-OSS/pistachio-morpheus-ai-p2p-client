use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;

use super::helpers::require_wallet;
use super::inference::{check_model_excluded, try_acquire_lane_quota, KeyLaneTracker};
use crate::template_store::TemplateStore;
use axum::Extension;

pub async fn anthropic_messages(
    auth: crate::access::Authenticated,
    keystore: Option<axum::Extension<Arc<crate::keystore::KeyStore>>>,
    template_store: Option<Extension<Arc<TemplateStore>>>,
    axum::Extension(lane_tracker): axum::Extension<Arc<KeyLaneTracker>>,
    State(client): State<Arc<MorpheusClient>>,
    Json(body): Json<crate::anthropic::AnthropicRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let _key_lane = try_acquire_lane_quota(&lane_tracker, &auth.0).await?;
    require_wallet(&client)?;

    if let Some(err) = check_model_excluded(&template_store, &body.model) {
        return Err(err);
    }

    use crate::anthropic;

    let trace_id = ulid::Ulid::new().to_string();
    let model_for_logging = body.model.clone();
    let request = anthropic::from_anthropic(body);

    let start = std::time::Instant::now();
    let result = match tokio::time::timeout(
        std::time::Duration::from_secs(120),
        client.chat(request, Some(trace_id.clone())),
    )
    .await
    {
        Ok(r) => r,
        Err(_) => Err(crate::Error::sdk(
            "request_timeout",
            "Request timed out — provider did not respond. Try a different model.",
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
            let mut json = serde_json::to_value(&anthropic_resp).unwrap_or_default();
            crate::provenance::sign_json("inference.messages", &mut json);
            Ok(Json(json))
        }
        Err(e) => {
            let status = crate::access::sdk_error_to_status(&e);
            Err((
                status,
                Json(serde_json::json!({
                    "type": "error",
                    "error": {
                        "type": e.code,
                        "message": e.message
                    }
                })),
            ))
        }
    }
}
