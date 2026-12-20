//! `/admin/api/rpc` write + diagnostic handlers: PUT, test, log, health.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use serde_json::json;

use drm3_rpc_pool::{
    BackoffPolicy, NoopMetrics, ReqwestTransport, RpcEndpoint as BaseRpcEndpoint,
    RpcPool as BasePool, RpcPoolConfig,
};

use crate::rpc_log;
use crate::rpc_store::{RpcStore, StoredRpcEndpoint};

// ── PUT /admin/api/rpc ──────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct PutRequest {
    endpoints: Vec<StoredRpcEndpoint>,
}

/// Replace the entire stored endpoint list. Expects an ordered list; the
/// priority field is normalized to the index on write so the UI can just
/// reorder and hit save.
pub async fn put_rpc_config(
    Extension(store): Extension<Arc<RpcStore>>,
    Json(req): Json<PutRequest>,
) -> impl IntoResponse {
    if req.endpoints.is_empty() {
        // Empty list = "fall back to env/default". Clear the store.
        if let Err(e) = store.clear() {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))).into_response();
        }
        crate::rpc::reload_shared_pool();
        return (
            StatusCode::OK,
            Json(json!({"endpoints": [], "cleared": true})),
        )
            .into_response();
    }

    // Normalize priority to list index (so the UI can drag-and-drop reorder
    // and just hit save without tracking priority manually).
    let mut normalized: Vec<StoredRpcEndpoint> = req
        .endpoints
        .into_iter()
        .enumerate()
        .map(|(i, mut ep)| {
            ep.id = None;
            ep.priority = i as u32;
            if ep.url.trim().is_empty() {
                ep.url.clear();
            }
            ep
        })
        .collect();

    // Reject empty URLs and duplicates.
    for ep in &normalized {
        if ep.url.is_empty() {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": "every endpoint must have a non-empty url"})),
            )
                .into_response();
        }
    }
    let mut seen = std::collections::HashSet::new();
    for ep in &normalized {
        if !seen.insert(ep.url.clone()) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": format!("duplicate endpoint url: {}", ep.url)})),
            )
                .into_response();
        }
    }

    // Strip outer whitespace on URLs (paste from browser often smuggles it in).
    for ep in normalized.iter_mut() {
        ep.url = ep.url.trim().to_string();
    }

    if let Err(e) = store.replace_all(&normalized) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))).into_response();
    }
    crate::rpc::reload_shared_pool();

    (
        StatusCode::OK,
        Json(json!({
            "endpoints": normalized,
            "saved": true,
        })),
    )
        .into_response()
}

// ── POST /admin/api/rpc/test ────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct TestRequest {
    url: String,
}

#[derive(Debug, Serialize)]
struct TestResponse {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    chain_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block_number: Option<String>,
    latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// Hit a prospective endpoint with `eth_blockNumber` + `eth_chainId` and
/// measure latency. Used by the "Test" button in the RPC settings UI.
pub async fn test_endpoint(Json(req): Json<TestRequest>) -> impl IntoResponse {
    let url = req.url.trim().to_string();
    if url.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "url is required"})),
        )
            .into_response();
    }

    let config = RpcPoolConfig {
        endpoints: vec![BaseRpcEndpoint {
            label: Some("test".into()),
            priority: 0,
            capabilities: vec![],
            max_rps: None,
            ..BaseRpcEndpoint::new(url.clone())
        }],
        ..Default::default()
    };
    let pool = match BasePool::new(
        config,
        Arc::new(ReqwestTransport::with_timeout(Duration::from_secs(8))),
        Arc::new(NoopMetrics),
        BackoffPolicy::default(),
    ) {
        Ok(p) => p,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": e.to_string()})),
            )
                .into_response();
        }
    };

    let start = Instant::now();
    let block_result = pool.call("eth_blockNumber", json!([])).await;
    let chain_result = pool.call("eth_chainId", json!([])).await;
    let latency_ms = start.elapsed().as_millis() as u64;

    match (block_result, chain_result) {
        (Ok(block), Ok(chain)) => (
            StatusCode::OK,
            Json(TestResponse {
                ok: true,
                chain_id: chain.as_str().map(|s| s.to_string()),
                block_number: block.as_str().map(|s| s.to_string()),
                latency_ms,
                error: None,
            }),
        )
            .into_response(),
        (Err(e), _) | (_, Err(e)) => (
            StatusCode::OK,
            Json(TestResponse {
                ok: false,
                chain_id: None,
                block_number: None,
                latency_ms,
                error: Some(e.to_string()),
            }),
        )
            .into_response(),
    }
}

// ── GET /admin/api/rpc/log ────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct RpcLogQuery {
    pub offset: Option<usize>,
    pub limit: Option<usize>,
    pub method: Option<String>,
    pub endpoint: Option<String>,
    pub errors_only: Option<bool>,
}

pub async fn get_rpc_log(
    axum::extract::Query(q): axum::extract::Query<RpcLogQuery>,
) -> impl IntoResponse {
    let page = rpc_log::query(
        q.offset.unwrap_or(0),
        q.limit.unwrap_or(100).min(500),
        q.method.as_deref(),
        q.endpoint.as_deref(),
        q.errors_only.unwrap_or(false),
    );
    Json(page)
}

// ── GET /admin/api/rpc/health ─────────────────────────────────────────

pub async fn get_rpc_health() -> impl IntoResponse {
    Json(rpc_log::endpoint_stats())
}
