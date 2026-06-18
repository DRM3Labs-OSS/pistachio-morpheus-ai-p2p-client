//! API key and group management route handlers.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};

/// GET /admin/api/keys — list API keys
pub async fn list_api_keys(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let include_revoked = params.get("all").map(|v| v == "true").unwrap_or(false);
    let group = params.get("group").map(|s| s.as_str());
    match ks.list_keys(include_revoked, group) {
        Ok(keys) => Json(serde_json::json!({ "keys": keys, "count": keys.len() })).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}

/// POST /admin/api/keys — create a new API key
pub async fn create_api_key(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("unnamed");
    let group = body.get("group").and_then(|v| v.as_str());
    let notes = body.get("notes").and_then(|v| v.as_str());
    let role = body
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("inference");
    match ks.create_key(name, group, notes, role) {
        Ok(record) => (StatusCode::CREATED, Json(serde_json::json!(record))).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}

/// DELETE /admin/api/keys/:key_id — revoke an API key
pub async fn revoke_api_key(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
    axum::extract::Path(key_id): axum::extract::Path<String>,
) -> impl IntoResponse {
    match ks.revoke_key(&key_id) {
        Ok(record) => Json(serde_json::json!(record)).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}

/// GET /admin/api/groups — list all groups
pub async fn list_api_groups(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
) -> impl IntoResponse {
    match ks.list_groups() {
        Ok(groups) => {
            Json(serde_json::json!({ "groups": groups, "count": groups.len() })).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}

/// PATCH /admin/api/keys/:key_id — update rate limits and model restrictions
pub async fn update_api_key(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
    axum::extract::Path(key_id): axum::extract::Path<String>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let rpm = body.get("rate_limit_rpm").and_then(|v| v.as_i64());
    let rpd = body.get("rate_limit_rpd").and_then(|v| v.as_i64());
    let allowed_models = body.get("allowed_models").map(|v| v.to_string());
    let max_tokens = body.get("max_tokens_per_request").and_then(|v| v.as_i64());
    let lane_quota = body.get("lane_quota").and_then(|v| v.as_i64());

    match ks.update_key_limits(
        &key_id,
        rpm,
        rpd,
        allowed_models.as_deref(),
        max_tokens,
        lane_quota,
    ) {
        Ok(record) => Json(serde_json::json!(record)).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}

/// GET /admin/api/keys/:key_id/usage — get usage stats and recent history
pub async fn get_key_usage(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
    axum::extract::Path(key_id): axum::extract::Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let limit: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);

    let stats = match ks.get_usage_stats(&key_id) {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e })),
            )
                .into_response()
        }
    };

    let history = match ks.get_usage_history(&key_id, limit) {
        Ok(h) => h,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e })),
            )
                .into_response()
        }
    };

    Json(serde_json::json!({
        "stats": stats,
        "history": history,
    }))
    .into_response()
}

/// GET /admin/api/usage — aggregate usage across all keys
pub async fn get_aggregate_usage(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
) -> impl IntoResponse {
    match ks.get_aggregate_usage() {
        Ok(data) => Json(data).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}

/// POST /admin/api/groups — create a new group
pub async fn create_api_group(
    Extension(ks): Extension<Arc<crate::keystore::KeyStore>>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let name = match body.get("name").and_then(|v| v.as_str()) {
        Some(n) => n,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": "name required" })),
            )
                .into_response()
        }
    };
    let notes = body.get("notes").and_then(|v| v.as_str());
    match ks.create_group(name, notes) {
        Ok(group) => (StatusCode::CREATED, Json(serde_json::json!(group))).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": e })),
        )
            .into_response(),
    }
}
