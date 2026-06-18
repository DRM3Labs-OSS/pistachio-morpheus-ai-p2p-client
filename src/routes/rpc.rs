//! `/admin/api/rpc` route handlers — list, save, and test Base RPC endpoints.
//!
//! These are **Base chain RPCs** (llamarpc, publicnode, alchemy, infura, …),
//! not Morpheus RPCs. Morpheus runs on Base.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use serde::Serialize;

use drm3_rpc_pool::RpcCapability;

use crate::rpc::DEFAULT_RPC_ENDPOINTS;
use crate::rpc_store::RpcStore;

// ── Response shapes ─────────────────────────────────────────────────

/// Live health/status snapshot for a single endpoint, returned by `GET`.
#[derive(Debug, Serialize)]
struct EndpointView {
    url: String,
    label: Option<String>,
    priority: u32,
    capabilities: Vec<RpcCapability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_rps: Option<u32>,
}

#[derive(Debug, Serialize)]
struct GetResponse {
    endpoints: Vec<EndpointView>,
    /// Where the list came from: "store", "env", or "default".
    source: &'static str,
    /// Effective env-var name if source == "env".
    #[serde(skip_serializing_if = "Option::is_none")]
    env_source: Option<&'static str>,
    /// Built-in default endpoints (always included for reference).
    defaults: Vec<String>,
    /// When true, URLs containing API keys have been redacted.
    #[serde(skip_serializing_if = "Option::is_none")]
    hidden: Option<bool>,
    /// Operator-configured message shown when endpoints are hidden.
    #[serde(skip_serializing_if = "Option::is_none")]
    hidden_message: Option<String>,
}

fn should_hide_rpc() -> bool {
    std::env::var("HIDE_RPC_ENDPOINTS")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false)
}

fn hide_message() -> Option<String> {
    std::env::var("HIDE_RPC_MESSAGE")
        .ok()
        .filter(|s| !s.is_empty())
}

fn redact_url(url: &str) -> String {
    if let Some(pos) = url.find("/v2/") {
        let base = &url[..pos + 4];
        format!("{}***", base)
    } else if let Some(pos) = url.find("/v1/") {
        let base = &url[..pos + 4];
        format!("{}***", base)
    } else {
        url.to_string()
    }
}

fn redact_endpoints(endpoints: &mut [EndpointView]) {
    for ep in endpoints.iter_mut() {
        ep.url = redact_url(&ep.url);
    }
}

// ── GET /admin/api/rpc ──────────────────────────────────────────────

/// List the effective RPC list. Order of precedence, documented in
/// `Config::create_rpc_pool`:
///
/// 1. SQLite store (`rpc_endpoints` table) — highest priority.
/// 2. `BASE_RPC_URLS` env var (comma-separated).
/// 3. Crate default list.
pub async fn get_rpc_config(Extension(store): Extension<Arc<RpcStore>>) -> impl IntoResponse {
    let hide = should_hide_rpc();
    let msg = if hide { hide_message() } else { None };

    // 1. SQLite store first.
    match store.list() {
        Ok(rows) if !rows.is_empty() => {
            let mut endpoints: Vec<EndpointView> = rows
                .into_iter()
                .map(|r| EndpointView {
                    url: r.url,
                    label: r.label,
                    priority: r.priority,
                    capabilities: r.capabilities,
                    max_rps: r.max_rps,
                })
                .collect();
            if hide {
                redact_endpoints(&mut endpoints);
            }
            return (
                StatusCode::OK,
                Json(GetResponse {
                    endpoints,
                    source: "store",
                    env_source: None,
                    defaults: DEFAULT_RPC_ENDPOINTS
                        .iter()
                        .map(|s| s.to_string())
                        .collect(),
                    hidden: if hide { Some(true) } else { None },
                    hidden_message: msg,
                }),
            )
                .into_response();
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!("RpcStore list failed: {e}");
        }
    }

    // 2. Merge env var URLs + defaults into one list.
    let env_urls = crate::rpc::parse_env_override();
    let has_env = env_urls.is_some();
    let mut all_urls: Vec<String> = env_urls.unwrap_or_default();
    for default in DEFAULT_RPC_ENDPOINTS {
        if !all_urls.iter().any(|u| u == *default) {
            all_urls.push(default.to_string());
        }
    }
    if all_urls.is_empty() {
        all_urls = DEFAULT_RPC_ENDPOINTS
            .iter()
            .map(|s| s.to_string())
            .collect();
    }

    let mut endpoints: Vec<EndpointView> = all_urls
        .into_iter()
        .enumerate()
        .map(|(i, url)| EndpointView {
            url,
            label: None,
            priority: i as u32,
            capabilities: vec![],
            max_rps: None,
        })
        .collect();
    if hide {
        redact_endpoints(&mut endpoints);
    }
    (
        StatusCode::OK,
        Json(GetResponse {
            endpoints,
            source: if has_env { "env" } else { "default" },
            env_source: if has_env { Some("BASE_RPC_URLS") } else { None },
            defaults: DEFAULT_RPC_ENDPOINTS
                .iter()
                .map(|s| s.to_string())
                .collect(),
            hidden: if hide { Some(true) } else { None },
            hidden_message: msg,
        }),
    )
        .into_response()
}

pub use super::rpc_write::{
    get_rpc_health, get_rpc_log, put_rpc_config, test_endpoint, PutRequest, TestRequest,
};
