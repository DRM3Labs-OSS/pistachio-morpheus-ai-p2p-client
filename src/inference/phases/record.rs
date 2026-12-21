use crate::inference::types::*;
use crate::logs::{self, LogCategory, LogEntry, LogLevel};
use crate::MorpheusClient;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn record_success(
    client: &MorpheusClient,
    model_name: &str,
    session_id: &str,
    provider_addr: &str,
    provider_duration: std::time::Duration,
    total_duration: std::time::Duration,
    response: &ChatResponse,
    source: &str,
    run_id: &Option<String>,
    trace_id: Option<String>,
    step: InferenceStep,
) {
    let trace_id_clone = trace_id.clone();
    logs::log_with_trace(
        LogEntry::new(
            LogLevel::Info,
            LogCategory::Inference,
            format!("Chat completed: {}", model_name),
        )
        .with_data(serde_json::json!({
            "model": model_name,
            "provider": &provider_addr[..provider_addr.len().min(20)],
            "prompt_tokens": response.usage.prompt_tokens,
            "completion_tokens": response.usage.completion_tokens,
            "total_tokens": response.usage.total_tokens,
            "tokens": response.usage.total_tokens,
            "result_preview": response.choices.first().map(|c| {
                let trimmed = c.message.content.trim();
                if trimmed.chars().count() <= 120 {
                    trimmed.to_string()
                } else {
                    let mut out: String = trimmed.chars().take(117).collect();
                    out.push('\u{2026}');
                    out
                }
            }),
            "finish_reason": response.choices.first().map(|c| c.finish_reason.clone()),
            "provider_ms": provider_duration.as_millis(),
            "attempt": 1,
            "session": &session_id[..session_id.len().min(18)],
            "source": source,
            "step": step,
        }))
        .with_duration(total_duration.as_millis() as u64),
        trace_id,
    )
    .await;

    if let Some(ref metrics) = client.metrics_store {
        metrics.record_tokens(
            session_id,
            model_name,
            response.usage.completion_tokens,
            response.usage.prompt_tokens,
            provider_duration.as_millis() as u64,
        );
    }

    if let Some(ref telem) = client.telemetry {
        let mut evt = crate::telemetry_store::TelemetryEvent::inference(
            model_name,
            session_id,
            provider_addr,
        );
        evt.total_ms = Some(total_duration.as_millis() as i64);
        evt.provider_ms = Some(provider_duration.as_millis() as i64);
        evt.prompt_tokens = Some(response.usage.prompt_tokens as i64);
        evt.completion_tokens = Some(response.usage.completion_tokens as i64);
        evt.finish_reason = response.choices.first().map(|c| c.finish_reason.clone());
        evt.source = Some(source.to_string());
        evt.trace_id = trace_id_clone;
        evt.attempt = Some(1);
        telem.record(&evt);
    }

    if let Some(ref health) = client.health_store {
        let _ = health.record(&crate::model_health_store::ModelHealthRecord {
            id: None,
            provider: provider_addr[..provider_addr.len().min(42)].to_string(),
            model: model_name.to_string(),
            status: "alive".to_string(),
            latency_ms: Some(provider_duration.as_millis() as i64),
            prompt_tokens: Some(response.usage.prompt_tokens as i64),
            completion_tokens: Some(response.usage.completion_tokens as i64),
            response: None,
            error: None,
            attempts: 1,
            source: source.to_string(),
            run_id: run_id.clone(),
            created_at: String::new(),
            session_id: None,
            endpoint: None,
            stake_ms: None,
            cooldown_ms: None,
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn record_failure(
    client: &MorpheusClient,
    model_name: &str,
    session_id: &str,
    provider_addr: &str,
    start_time: std::time::Instant,
    error: &str,
    source: &str,
    run_id: &Option<String>,
    step: InferenceStep,
) {
    crate::provider_reputation::record_stream_failure(provider_addr);
    let lane_stats = client.lane_stats().await;
    crate::logs::error_with_data(
        crate::logs::LogCategory::Inference,
        format!("Inference failed: {}", &error[..error.len().min(60)]),
        serde_json::json!({
            "attempt": 1,
            "step": step,
            "session": &session_id[..session_id.len().min(18)],
            "provider": &provider_addr[..provider_addr.len().min(20)],
            "model": model_name,
            "lanes_active": lane_stats.active,
            "lanes_total": lane_stats.max,
            "error": error,
        }),
    )
    .await;

    if let Some(ref telem) = client.telemetry {
        let mut evt = crate::telemetry_store::TelemetryEvent::inference(
            model_name,
            session_id,
            provider_addr,
        );
        evt.total_ms = Some(start_time.elapsed().as_millis() as i64);
        evt.ok = false;
        evt.error = Some(error[..error.len().min(200)].to_string());
        evt.source = Some(source.to_string());
        evt.attempt = Some(1);
        telem.record(&evt);
    }

    if let Some(ref health) = client.health_store {
        let _ = health.record(&crate::model_health_store::ModelHealthRecord {
            id: None,
            provider: provider_addr[..provider_addr.len().min(42)].to_string(),
            model: model_name.to_string(),
            status: "failed".to_string(),
            latency_ms: Some(start_time.elapsed().as_millis() as i64),
            prompt_tokens: None,
            completion_tokens: None,
            response: None,
            error: Some(error[..error.len().min(200)].to_string()),
            attempts: 1,
            source: source.to_string(),
            run_id: run_id.clone(),
            created_at: String::new(),
            session_id: None,
            endpoint: None,
            stake_ms: None,
            cooldown_ms: None,
        });
    }
}
