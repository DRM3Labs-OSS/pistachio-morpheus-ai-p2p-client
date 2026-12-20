//! Local cached Base JSON-RPC proxy (`pistachio rpc-proxy`).
//!
//! Exposes Pistachio's shared zero-cost multi-RPC peer pool + read-through
//! singleflight cache on an HTTP JSON-RPC 2.0 endpoint (default
//! `127.0.0.1:8545`). Any external tool — another Pistachio process, a
//! Morpheus provider node, or Foundry `cast` — can point at this proxy and
//! share the free Base RPC fleet without paying for Alchemy or hitting 429s.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use drm3_rpc_pool::{ForwardResult, RpcPool};
use serde_json::{json, Value};

use super::bridge::shared_pool;
use super::cache::{shared_read_cache, RpcReadCache};

#[derive(Clone)]
pub struct RpcProxyState {
    pinned_pool: Option<Arc<RpcPool>>,
    cache: Arc<RpcReadCache>,
}

impl RpcProxyState {
    pub fn shared() -> Self {
        Self {
            pinned_pool: None,
            cache: shared_read_cache(),
        }
    }

    pub fn with_pool(pool: Arc<RpcPool>, cache: Arc<RpcReadCache>) -> Self {
        Self {
            pinned_pool: Some(pool),
            cache,
        }
    }

    fn resolve_pool(&self) -> Arc<RpcPool> {
        self.pinned_pool.clone().unwrap_or_else(shared_pool)
    }
}

/// Build the Axum router for the local Base JSON-RPC proxy.
pub fn build_proxy_router(state: RpcProxyState) -> Router {
    Router::new()
        .route("/", post(handle_rpc))
        .route("/health", get(handle_health))
        .with_state(state)
}

/// Run the local Base JSON-RPC proxy until `Ctrl-C` / shutdown.
pub async fn serve_rpc_proxy(listen: &str) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(listen).await?;
    let bound = listener.local_addr()?;
    let pool = shared_pool();
    tracing::info!(
        listen = %bound,
        endpoints = pool.len(),
        "Starting local cached Base JSON-RPC proxy"
    );
    println!("Pistachio Base RPC Proxy listening on http://{}", bound);
    println!(
        "  Upstream pool: {} free/configured Base mainnet endpoints (zero-cost peer failover + cache)",
        pool.len()
    );
    println!("  Health check:  http://{}/health", bound);

    let app = build_proxy_router(RpcProxyState::shared());
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

async fn handle_health(State(state): State<RpcProxyState>) -> impl IntoResponse {
    let pool = state.resolve_pool();
    let status = pool.status();
    let healthy = status
        .iter()
        .filter(|s| s.health.consecutive_failures < 2)
        .count();
    let cache_stats = state.cache.stats();
    (
        StatusCode::OK,
        Json(json!({
            "status": if healthy > 0 { "ok" } else { "degraded" },
            "endpoints_total": status.len(),
            "endpoints_healthy": healthy,
            "cache": cache_stats,
        })),
    )
}

const MAX_BATCH_SIZE: usize = 256;
const BATCH_CHUNK_CONCURRENCY: usize = 16;

async fn handle_rpc(
    State(state): State<RpcProxyState>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    match payload {
        Value::Array(batch) => {
            if batch.is_empty() {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "jsonrpc": "2.0",
                        "id": null,
                        "error": { "code": -32600, "message": "empty JSON-RPC batch" }
                    })),
                );
            }
            if batch.len() > MAX_BATCH_SIZE {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "jsonrpc": "2.0",
                        "id": null,
                        "error": {
                            "code": -32600,
                            "message": format!("batch exceeds maximum size of {}", MAX_BATCH_SIZE)
                        }
                    })),
                );
            }
            // Fan out batch items across the free RPC fleet in bounded chunks
            // while preserving exact JSON-RPC response ordering.
            let mut responses = Vec::with_capacity(batch.len());
            for chunk in batch.chunks(BATCH_CHUNK_CONCURRENCY) {
                let futs = chunk.iter().cloned().map(|item| dispatch_one(&state, item));
                responses.extend(futures::future::join_all(futs).await);
            }
            (StatusCode::OK, Json(Value::Array(responses)))
        }
        single => {
            let resp = dispatch_one(&state, single).await;
            (StatusCode::OK, Json(resp))
        }
    }
}

async fn dispatch_one(state: &RpcProxyState, item: Value) -> Value {
    let id = item.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = item.get("method").and_then(|v| v.as_str()) else {
        return json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32600, "message": "missing JSON-RPC method" }
        });
    };
    let params = item
        .get("params")
        .cloned()
        .unwrap_or_else(|| Value::Array(vec![]));
    let pool = state.resolve_pool();

    match state.cache.forward_through(&pool, method, params).await {
        Ok(ForwardResult::Result(result)) => {
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
        }
        Ok(ForwardResult::Error {
            code,
            message,
            data,
        }) => {
            let mut err = json!({ "code": code, "message": message });
            if let Some(d) = data {
                err["data"] = d;
            }
            json!({ "jsonrpc": "2.0", "id": id, "error": err })
        }
        Err(e) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32000, "message": e.to_string() }
        }),
    }
}
