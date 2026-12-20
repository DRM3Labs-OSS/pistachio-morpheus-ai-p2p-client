use crate::inference::types::*;
use crate::logs::{self, LogCategory};
use crate::MorpheusClient;

pub(crate) struct SetupResult {
    pub start_time: std::time::Instant,
    pub model_name: String,
    pub model_id: String,
}

pub(crate) async fn setup(
    client: &MorpheusClient,
    request: &ChatRequest,
    trace_id: Option<&str>,
) -> SetupResult {
    let start_time = std::time::Instant::now();
    let model_name = request.model.clone();

    logs::info_with_data_and_trace(
        LogCategory::Inference,
        format!("Chat request for {}", model_name),
        serde_json::json!({
            "model": model_name,
            "messages": request.messages.len(),
            "max_tokens": request.max_tokens,
            "stream": false
        }),
        trace_id.map(|s| s.to_string()),
    )
    .await;

    let model_id = client.resolve_model_id(&model_name).await;
    tracing::info!(
        "chat: model='{}' resolved_id='{}...'",
        model_name,
        &model_id[..model_id.len().min(14)]
    );

    SetupResult {
        start_time,
        model_name,
        model_id,
    }
}
