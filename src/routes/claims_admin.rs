//! Admin/query claim route handlers (list, force-release, events, mine).

use axum::extract::Path;
use axum::response::Json;
use axum::Extension;
use serde::Deserialize;
use std::sync::Arc;

use crate::session::claims::ClaimStore;

pub async fn my_claims(
    Extension(claims): Extension<Arc<ClaimStore>>,
    auth: crate::access::Authenticated,
) -> Json<serde_json::Value> {
    let api_key_id = auth.0.key_id.unwrap_or_default();

    match claims.list_by_key(&api_key_id).await {
        Ok(list) => Json(serde_json::json!({ "claims": list })),
        Err(e) => Json(serde_json::json!({
            "error": "query_failed",
            "message": e.to_string(),
        })),
    }
}

pub async fn list_all_claims(
    Extension(claims): Extension<Arc<ClaimStore>>,
) -> Json<serde_json::Value> {
    match claims.list_all().await {
        Ok(list) => Json(serde_json::json!({ "claims": list, "total": list.len() })),
        Err(e) => Json(serde_json::json!({
            "error": "query_failed",
            "message": e.to_string(),
        })),
    }
}

pub async fn force_release_claim(
    Extension(claims): Extension<Arc<ClaimStore>>,
    Path(claim_id): Path<String>,
) -> Json<serde_json::Value> {
    match claims.force_release(&claim_id).await {
        Ok(true) => Json(serde_json::json!({ "released": true })),
        Ok(false) => Json(serde_json::json!({
            "error": "not_found",
            "message": format!("Claim {} not found", claim_id),
        })),
        Err(e) => Json(serde_json::json!({
            "error": "release_failed",
            "message": e.to_string(),
        })),
    }
}

#[derive(Deserialize)]
pub struct EventsQuery {
    pub limit: Option<usize>,
    pub claim_id: Option<String>,
}

pub async fn claim_events(
    Extension(claims): Extension<Arc<ClaimStore>>,
    axum::extract::Query(q): axum::extract::Query<EventsQuery>,
) -> Json<serde_json::Value> {
    let limit = q.limit.unwrap_or(100).min(500);
    match claims.events(limit, q.claim_id.as_deref()).await {
        Ok(events) => Json(serde_json::json!({ "events": events, "total": events.len() })),
        Err(e) => Json(serde_json::json!({
            "error": "query_failed",
            "message": e.to_string(),
        })),
    }
}

pub async fn release_session(
    Extension(claims): Extension<Arc<ClaimStore>>,
    auth: crate::access::Authenticated,
    Json(req): Json<super::claims::ReleaseRequest>,
) -> Json<serde_json::Value> {
    let api_key_id = auth.0.key_id.unwrap_or_default();

    match claims.release(&req.claim_id, &api_key_id).await {
        Ok(true) => Json(serde_json::json!({ "released": true })),
        Ok(false) => Json(serde_json::json!({
            "error": "not_found",
            "message": format!("Claim {} not found or not owned by this key", req.claim_id),
        })),
        Err(e) => Json(serde_json::json!({
            "error": "release_failed",
            "message": e.to_string(),
        })),
    }
}
