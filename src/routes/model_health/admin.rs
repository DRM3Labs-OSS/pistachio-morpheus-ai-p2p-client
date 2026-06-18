//! Model health admin endpoints: delete run, compact, flush, record, clear.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};

use crate::model_health_store::{ModelHealthRecord, ModelHealthStore};

/// DELETE /admin/api/model-health/runs/:run_id — delete a specific run
pub async fn delete_run(
    Extension(store): Extension<Arc<ModelHealthStore>>,
    axum::extract::Path(run_id): axum::extract::Path<String>,
) -> impl IntoResponse {
    match store.delete_run(&run_id) {
        Ok(deleted) => Json(serde_json::json!({
            "ok": true,
            "run_id": run_id,
            "deleted": deleted,
        }))
        .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /admin/api/model-health/compact — compact traces to timeseries, flush old
pub async fn compact(
    Extension(store): Extension<Arc<ModelHealthStore>>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let retain_days: u64 = body
        .get("retain_days")
        .and_then(|v| v.as_u64())
        .unwrap_or(7);

    match store.compact(retain_days) {
        Ok((deleted, ts_count)) => Json(serde_json::json!({
            "ok": true,
            "traces_deleted": deleted,
            "timeseries_rows": ts_count,
            "retain_days": retain_days,
        }))
        .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /admin/api/model-health/flush — flush all traces (compact first)
pub async fn flush(Extension(store): Extension<Arc<ModelHealthStore>>) -> impl IntoResponse {
    match store.flush_all_traces() {
        Ok(count) => Json(serde_json::json!({
            "ok": true,
            "traces_flushed": count,
        }))
        .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /admin/api/model-health — record results (batch, from canary or other sources)
pub async fn record_results(
    Extension(store): Extension<Arc<ModelHealthStore>>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let results = match body.get("results").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "results array required"})),
            )
                .into_response()
        }
    };

    let run_id = body.get("runId").and_then(|v| v.as_str()).map(String::from);
    let source = body
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("chat");

    let records: Vec<ModelHealthRecord> = results
        .iter()
        .filter_map(|r| {
            Some(ModelHealthRecord {
                id: None,
                provider: r.get("provider")?.as_str()?.to_string(),
                model: r.get("model")?.as_str()?.to_string(),
                status: r.get("status")?.as_str()?.to_string(),
                latency_ms: r.get("latencyMs").and_then(|v| v.as_i64()),
                prompt_tokens: r.get("promptTokens").and_then(|v| v.as_i64()),
                completion_tokens: r.get("completionTokens").and_then(|v| v.as_i64()),
                response: r.get("response").and_then(|v| v.as_str()).map(String::from),
                error: r.get("error").and_then(|v| v.as_str()).map(String::from),
                attempts: r.get("attempts").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                source: source.to_string(),
                run_id: run_id.clone(),
                created_at: String::new(),
                session_id: r
                    .get("sessionId")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                endpoint: r.get("endpoint").and_then(|v| v.as_str()).map(String::from),
                stake_ms: r.get("stakeMs").and_then(|v| v.as_i64()),
                cooldown_ms: r.get("cooldownMs").and_then(|v| v.as_i64()),
            })
        })
        .collect();

    match store.record_batch(&records) {
        Ok(()) => {
            let count = records.len();
            Json(serde_json::json!({
                "recorded": count,
                "ok": true,
            }))
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// DELETE /admin/api/model-health — clear all health data
pub async fn clear_health(Extension(store): Extension<Arc<ModelHealthStore>>) -> impl IntoResponse {
    match store.clear() {
        Ok(count) => Json(serde_json::json!({ "cleared": count, "ok": true })).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}
