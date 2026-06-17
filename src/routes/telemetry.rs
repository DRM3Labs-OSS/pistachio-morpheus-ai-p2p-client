use std::sync::Arc;

use axum::extract::Query;
use axum::{Extension, Json};
use serde::Deserialize;

use crate::telemetry_store::TelemetryStore;

#[derive(Deserialize)]
pub struct TelemetryParams {
    pub event: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub session: Option<String>,
    pub ok: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn get_telemetry(
    Extension(store): Extension<Arc<TelemetryStore>>,
    Query(params): Query<TelemetryParams>,
) -> Json<serde_json::Value> {
    let limit = params.limit.unwrap_or(100).min(1000);
    let offset = params.offset.unwrap_or(0);

    let result = store
        .query(
            params.event.as_deref(),
            params.model.as_deref(),
            params.provider.as_deref(),
            params.session.as_deref(),
            params.ok,
            limit,
            offset,
        )
        .await;

    Json(serde_json::json!(result))
}

pub async fn get_telemetry_summary(
    Extension(store): Extension<Arc<TelemetryStore>>,
) -> Json<serde_json::Value> {
    Json(serde_json::json!(store.summary().await))
}

pub async fn delete_telemetry(
    Extension(store): Extension<Arc<TelemetryStore>>,
) -> Json<serde_json::Value> {
    let deleted = store.trim(0).await;
    Json(serde_json::json!({ "deleted": deleted, "ok": true }))
}
