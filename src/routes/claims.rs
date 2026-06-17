//! Session claim routes — consumer lane mutex.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Json;
use axum::Extension;
use serde::Deserialize;
use std::sync::Arc;

use crate::session::claims::ClaimStore;
use crate::MorpheusClient;

#[derive(Deserialize)]
pub struct ClaimRequest {
    pub model: String,
    #[serde(default = "default_idle_timeout")]
    pub idle_timeout_secs: u64,
}

fn default_idle_timeout() -> u64 {
    300
}

#[derive(Deserialize)]
pub struct ReleaseRequest {
    pub claim_id: String,
}

pub(super) fn extract_api_key_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|k| k.to_string())
}

pub async fn claim_session(
    State(client): State<Arc<MorpheusClient>>,
    Extension(claims): Extension<Arc<ClaimStore>>,
    headers: HeaderMap,
    Json(req): Json<ClaimRequest>,
) -> Json<serde_json::Value> {
    let api_key_id = match extract_api_key_id(&headers) {
        Some(k) => k,
        None => {
            return Json(serde_json::json!({
                "error": "missing_auth",
                "message": "Authorization header required"
            }));
        }
    };

    let mut pool = client.session_manager.pool_mut().await;
    let model_lower = req.model.to_lowercase();
    let resolved_model_id = client.resolve_model_id(&req.model).await;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let expiry_buffer = now + 120;

    let mut candidate: Option<(String, String, u64)> = None;
    for (model_id, sessions) in &mut pool.sessions {
        let bucket_match = *model_id == resolved_model_id
            || model_id.to_lowercase().contains(&model_lower)
            || model_lower.contains(&model_id.to_lowercase())
            || *model_id == "all";

        if !bucket_match {
            continue;
        }

        for session in sessions.iter_mut() {
            if session.expires_at <= expiry_buffer {
                continue;
            }

            if session.in_use {
                continue;
            }

            let already_claimed = claims
                .get_by_session_id(&session.id)
                .await
                .ok()
                .flatten()
                .is_some();

            if already_claimed {
                continue;
            }

            session.in_use = true;
            candidate = Some((session.id.clone(), model_id.clone(), session.expires_at));
            break;
        }
        if candidate.is_some() {
            break;
        }
    }

    // If pool has nothing, check chain cache (covers freshly created sessions)
    if candidate.is_none() {
        drop(pool);
        if let Some(snapshot) = client.chain_session_cache.snapshot().await {
            for s in &snapshot.enriched_active {
                let model_name = s.model_name.to_lowercase();
                if model_name != model_lower
                    && !model_name.contains(&model_lower)
                    && !model_lower.contains(&model_name)
                {
                    continue;
                }
                if s.ends_at <= expiry_buffer {
                    continue;
                }
                let already_claimed = claims
                    .get_by_session_id(&s.id_hex)
                    .await
                    .ok()
                    .flatten()
                    .is_some();
                if already_claimed {
                    continue;
                }
                candidate = Some((s.id_hex.clone(), s.model_id_hex.clone(), s.ends_at));
                break;
            }
        }
    } else {
        drop(pool);
    }

    let (session_id, model_id, expires_at) = match candidate {
        Some(c) => c,
        None => {
            let pool = client.session_manager.pool().await;
            let total: usize = pool.sessions.values().map(|v| v.len()).sum();
            let claimed_count = claims.list_all().await.map(|c| c.len()).unwrap_or(0);
            return Json(serde_json::json!({
                "error": "no_available_sessions",
                "message": format!("No unclaimed sessions for model '{}'", req.model),
                "model": req.model,
                "total_sessions": total,
                "claimed": claimed_count,
            }));
        }
    };

    let provider_addr = {
        let pool = client.session_manager.pool().await;
        pool.sessions
            .values()
            .flatten()
            .find(|s| s.id == session_id)
            .map(|s| s.provider.clone())
            .unwrap_or_default()
    };
    let provider = client
        .provider_client
        .get_endpoint(&provider_addr)
        .await
        .unwrap_or_default();

    match claims
        .claim(
            &session_id,
            &model_id,
            &api_key_id,
            expires_at,
            req.idle_timeout_secs,
        )
        .await
    {
        Ok(claim) => Json(serde_json::json!({
            "claim_id": claim.claim_id,
            "session_id": claim.session_id,
            "model": req.model,
            "model_id": claim.model_id,
            "provider": provider,
            "expires_at": claim.expires_at,
            "idle_timeout_secs": claim.idle_timeout_secs,
            "claimed_at": claim.claimed_at,
        })),
        Err(e) => {
            let mut pool = client.session_manager.pool_mut().await;
            for sessions in pool.sessions.values_mut() {
                if let Some(s) = sessions.iter_mut().find(|s| s.id == session_id) {
                    s.in_use = false;
                }
            }
            Json(serde_json::json!({
                "error": "claim_failed",
                "message": e.to_string(),
            }))
        }
    }
}

pub async fn release_session(
    Extension(claims): Extension<Arc<ClaimStore>>,
    headers: HeaderMap,
    Json(req): Json<ReleaseRequest>,
) -> Json<serde_json::Value> {
    let api_key_id = match extract_api_key_id(&headers) {
        Some(k) => k,
        None => {
            return Json(serde_json::json!({
                "error": "missing_auth",
                "message": "Authorization header required"
            }));
        }
    };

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

pub use super::claims_admin::{
    claim_events, force_release_claim, list_all_claims, my_claims, EventsQuery,
};
