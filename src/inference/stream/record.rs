//! Metrics / telemetry / health recording for a completed streamed response.

use std::time::Duration;

use crate::MorpheusClient;

/// Record token metrics, a telemetry event, and a health row for a streamed
/// inference that completed successfully.
#[allow(clippy::too_many_arguments)]
pub(super) fn record_stream_outcome(
    client: &MorpheusClient,
    session_id: &str,
    model_name: &str,
    provider_addr: &str,
    est_completion_tokens: u32,
    provider_duration: Duration,
    trace_id: &Option<String>,
) {
    let metrics_store = &client.metrics_store;
    let telemetry = &client.telemetry;
    let health_store = &client.health_store;

    if let Some(ref ms) = metrics_store {
        ms.record_tokens(
            session_id,
            model_name,
            est_completion_tokens,
            0,
            provider_duration.as_millis() as u64,
        );
    }
    if let Some(ref telem) = telemetry {
        let mut evt = crate::telemetry_store::TelemetryEvent::inference(
            model_name,
            session_id,
            provider_addr,
        );
        evt.total_ms = Some(provider_duration.as_millis() as i64);
        evt.provider_ms = Some(provider_duration.as_millis() as i64);
        evt.completion_tokens = Some(est_completion_tokens as i64);
        evt.finish_reason = Some("stop".to_string());
        evt.source = Some("chat_stream".to_string());
        evt.trace_id = trace_id.clone();
        evt.attempt = Some(1);
        telem.record(&evt);
    }
    if let Some(ref hs) = health_store {
        let _ = hs.record(&crate::model_health_store::ModelHealthRecord {
            id: None,
            provider: provider_addr[..provider_addr.len().min(42)].to_string(),
            model: model_name.to_string(),
            status: "alive".to_string(),
            latency_ms: Some(provider_duration.as_millis() as i64),
            prompt_tokens: None,
            completion_tokens: Some(est_completion_tokens as i64),
            response: None,
            error: None,
            attempts: 1,
            source: "chat_stream".to_string(),
            run_id: None,
            created_at: String::new(),
            session_id: None,
            endpoint: None,
            stake_ms: None,
            cooldown_ms: None,
        });
    }
}
