//! Model health read endpoints: summary, histogram, timeseries, stats, history.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};

use crate::model_health_store::ModelHealthStore;

/// GET /admin/api/model-health?source=canary — summary, optionally filtered by source
pub async fn get_summary(
    Extension(store): Extension<Arc<ModelHealthStore>>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let result = match params.get("source") {
        Some(src) => store.summary_by_source(src),
        None => store.summary(),
    };
    match result {
        Ok(summaries) => {
            let total = summaries.len();
            Json(serde_json::json!({
                "models": summaries,
                "total": total,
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

/// GET /admin/api/model-health/histogram — lifetime per-model stats
pub async fn get_histogram(
    Extension(store): Extension<Arc<ModelHealthStore>>,
) -> impl IntoResponse {
    match store.histogram() {
        Ok(rows) => {
            let total = rows.len();
            Json(serde_json::json!({ "models": rows, "total": total })).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /admin/api/model-health/timeseries/:model — hourly rollups
pub async fn get_timeseries(
    Extension(store): Extension<Arc<ModelHealthStore>>,
    axum::extract::Path(model): axum::extract::Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let hours: u64 = params
        .get("hours")
        .and_then(|v| v.parse().ok())
        .unwrap_or(168);

    match store.timeseries(&model, hours) {
        Ok(rows) => {
            let count = rows.len();
            Json(serde_json::json!({ "model": model, "timeseries": rows, "count": count }))
                .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /admin/api/model-health/stats — DB size and row counts
pub async fn get_stats(Extension(store): Extension<Arc<ModelHealthStore>>) -> impl IntoResponse {
    match store.db_stats() {
        Ok(stats) => Json(serde_json::json!(stats)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /admin/api/model-health/:model — history for a specific model
pub async fn get_model_history(
    Extension(store): Extension<Arc<ModelHealthStore>>,
    axum::extract::Path(model): axum::extract::Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let limit: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(50);

    match store.history(&model, limit) {
        Ok(history) => {
            let count = history.len();
            Json(serde_json::json!({
                "model": model,
                "history": history,
                "count": count,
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
