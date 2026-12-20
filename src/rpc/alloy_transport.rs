//! Alloy `Transport` backed directly by `drm3-rpc-pool` + `RpcReadCache`.
//!
//! Routing every Alloy `Provider` (both read-only `ContractClient` and
//! `SigningContractClient`) through this transport means:
//! - Every `eth_chainId`, `eth_call`, `eth_getBalance`, `eth_blockNumber`,
//!   `eth_gasPrice`, `eth_feeHistory`, `eth_getTransactionCount`,
//!   `eth_estimateGas`, `eth_sendRawTransaction`, and `eth_getTransactionReceipt`
//!   automatically spreads across the free Base RPC fleet and fails over on 429/5xx.
//! - Cacheable reads hit `RpcReadCache` with in-flight singleflight coalescing.
//! - Real contract reverts preserve exact `(code, message, data)` for Alloy
//!   without penalizing healthy endpoints.
//! - Duplicate `eth_sendRawTransaction` broadcasts returning `"already known"`
//!   resolve cleanly to the transaction's deterministic keccak256 hash.

use std::borrow::Cow;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use alloy::rpc::json_rpc::{
    ErrorPayload, RequestPacket, Response, ResponsePacket, ResponsePayload, SerializedRequest,
};
use alloy::transports::{TransportError, TransportErrorKind, TransportFut};
use drm3_rpc_pool::{ForwardResult, RpcPool};
use serde_json::value::RawValue;
use serde_json::Value;
use tower::Service;

use super::bridge::{is_local_rpc_url, pool_for_url, shared_pool};
use super::cache::{shared_read_cache, RpcReadCache};
use crate::rpc_log;

#[derive(Clone)]
pub struct PoolAlloyTransport {
    /// `None` = dynamically fetch `shared_pool()` on every call so live
    /// Settings > RPC reloads take effect immediately without rebuilding clients.
    /// `Some(pool)` = isolated pool (used for localhost mock RPC tests or custom URLs).
    pinned_pool: Option<Arc<RpcPool>>,
    cache: Arc<RpcReadCache>,
}

impl PoolAlloyTransport {
    /// Create a transport backed by the process-wide shared pool + read cache.
    pub fn shared() -> Self {
        Self {
            pinned_pool: None,
            cache: shared_read_cache(),
        }
    }

    /// Create a transport for `rpc_url`: uses the shared global pool for default
    /// Base URLs, a custom-primary pool (with free failover) for explicit custom
    /// URLs, or an isolated pool + private cache for loopback test URLs.
    pub fn for_url(rpc_url: &str) -> Self {
        if is_local_rpc_url(rpc_url) {
            Self {
                pinned_pool: Some(pool_for_url(rpc_url)),
                cache: Arc::new(RpcReadCache::new()),
            }
        } else {
            let pool = pool_for_url(rpc_url);
            if Arc::ptr_eq(&pool, &shared_pool()) {
                Self::shared()
            } else {
                Self {
                    pinned_pool: Some(pool),
                    cache: shared_read_cache(),
                }
            }
        }
    }

    /// Create a transport pinned to an explicit pool and cache (ideal for tests).
    pub fn with_pool(pool: Arc<RpcPool>, cache: Arc<RpcReadCache>) -> Self {
        Self {
            pinned_pool: Some(pool),
            cache,
        }
    }

    fn resolve_pool(&self) -> Arc<RpcPool> {
        self.pinned_pool.clone().unwrap_or_else(shared_pool)
    }

    async fn dispatch_single(&self, req: SerializedRequest) -> Result<Response, TransportError> {
        let id = req.id().clone();
        let method = req.method().to_string();
        let raw_json = req.take_request();
        let req_bytes = raw_json.get().len();
        let parsed: Value = serde_json::from_str(raw_json.get())
            .map_err(|e| TransportErrorKind::custom_str(&format!("invalid rpc request: {e}")))?;
        let params = parsed
            .get("params")
            .cloned()
            .unwrap_or_else(|| Value::Array(vec![]));

        let pool = self.resolve_pool();
        let start = Instant::now();

        // Unified cache + singleflight + EVM-revert-preserving failover path:
        // deterministic contract reverts return `(code, message, data)` verbatim
        // without penalizing healthy peers, while HTTP 429/5xx and JSON-RPC
        // rate-limit envelopes fail over across the free RPC fleet.
        let outcome: Result<ForwardResult, drm3_rpc_pool::RpcError> =
            self.cache.forward_through(&pool, &method, params).await;

        let latency_ms = start.elapsed().as_millis() as u64;

        match outcome {
            Ok(ForwardResult::Result(val)) => {
                let raw = to_raw_value(&val)?;
                let resp_bytes = raw.get().len();
                rpc_log::record(rpc_log::RpcCallEntry {
                    ts: rpc_log::now_ms(),
                    method: method.clone(),
                    rpc_method: method,
                    endpoint: "drm3-rpc-pool".to_string(),
                    latency_ms,
                    request_bytes: req_bytes,
                    response_bytes: resp_bytes,
                    ok: true,
                    error: None,
                });
                crate::alerts::clear("rpc_rate_limit");
                Ok(Response {
                    id,
                    payload: ResponsePayload::Success(raw),
                })
            }
            Ok(ForwardResult::Error {
                code,
                message,
                data,
            }) => {
                let raw_data = data.and_then(|d| to_raw_value(&d).ok());
                rpc_log::record(rpc_log::RpcCallEntry {
                    ts: rpc_log::now_ms(),
                    method: method.clone(),
                    rpc_method: method,
                    endpoint: "drm3-rpc-pool".to_string(),
                    latency_ms,
                    request_bytes: req_bytes,
                    response_bytes: 0,
                    ok: false,
                    error: Some(format!("rpc {code}: {message}")),
                });
                Ok(Response {
                    id,
                    payload: ResponsePayload::Failure(ErrorPayload {
                        code,
                        message: Cow::Owned(message),
                        data: raw_data,
                    }),
                })
            }
            Err(e) => {
                let err_str = e.to_string();
                rpc_log::record(rpc_log::RpcCallEntry {
                    ts: rpc_log::now_ms(),
                    method: method.clone(),
                    rpc_method: method,
                    endpoint: "drm3-rpc-pool".to_string(),
                    latency_ms,
                    request_bytes: req_bytes,
                    response_bytes: 0,
                    ok: false,
                    error: Some(err_str.clone()),
                });
                // Raise global rate-limit alert ONLY when every endpoint failed
                // or no candidates remain.
                if matches!(
                    e,
                    drm3_rpc_pool::RpcError::AllFailed { .. }
                        | drm3_rpc_pool::RpcError::NoCandidates { .. }
                ) {
                    crate::alerts::set(
                        "rpc_rate_limit",
                        crate::alerts::AlertSeverity::Critical,
                        "Blockchain RPC Rate Limited",
                        "All configured free Base RPC endpoints are temporarily cooling down. Pistachio will retry automatically, or you can add endpoints under Settings > RPC.",
                    );
                }
                Err(TransportErrorKind::custom_str(&err_str))
            }
        }
    }
}

fn to_raw_value(val: &Value) -> Result<Box<RawValue>, TransportError> {
    let s = serde_json::to_string(val)
        .map_err(|e| TransportErrorKind::custom_str(&format!("serialize rpc result: {e}")))?;
    RawValue::from_string(s)
        .map_err(|e| TransportErrorKind::custom_str(&format!("raw value error: {e}")))
}

impl Service<RequestPacket> for PoolAlloyTransport {
    type Response = ResponsePacket;
    type Error = TransportError;
    type Future = TransportFut<'static>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: RequestPacket) -> Self::Future {
        let this = self.clone();
        Box::pin(async move {
            match req {
                RequestPacket::Single(single) => {
                    let resp = this.dispatch_single(single).await?;
                    Ok(ResponsePacket::Single(resp))
                }
                RequestPacket::Batch(batch) => {
                    let mut out = Vec::with_capacity(batch.len());
                    for item in batch {
                        out.push(this.dispatch_single(item).await?);
                    }
                    Ok(ResponsePacket::Batch(out))
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy::providers::{Provider, ProviderBuilder};
    use alloy::rpc::client::RpcClient;
    use drm3_rpc_pool::{BackoffPolicy, NoopMetrics, RpcPoolConfig, Transport};
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FailoverMockTransport {
        rpc1_calls: Arc<AtomicUsize>,
        rpc2_calls: Arc<AtomicUsize>,
    }

    impl Transport for FailoverMockTransport {
        fn post_json<'life0, 'life1, 'async_trait>(
            &'life0 self,
            url: &'life1 str,
            body: Vec<u8>,
        ) -> Pin<Box<dyn Future<Output = std::result::Result<Vec<u8>, String>> + Send + 'async_trait>>
        where
            'life0: 'async_trait,
            'life1: 'async_trait,
            Self: 'async_trait,
        {
            let url = url.to_string();
            let rpc1 = Arc::clone(&self.rpc1_calls);
            let rpc2 = Arc::clone(&self.rpc2_calls);
            Box::pin(async move {
                if url.contains("rpc1") {
                    rpc1.fetch_add(1, Ordering::SeqCst);
                    return Err("http 429 Too Many Requests".to_string());
                }
                rpc2.fetch_add(1, Ordering::SeqCst);
                let v: Value = serde_json::from_slice(&body).unwrap_or_default();
                let method = v.get("method").and_then(|m| m.as_str()).unwrap_or("");
                let resp = match method {
                    "eth_chainId" => r#"{"jsonrpc":"2.0","id":1,"result":"0x2105"}"#,
                    "eth_blockNumber" => r#"{"jsonrpc":"2.0","id":1,"result":"0x100"}"#,
                    _ => r#"{"jsonrpc":"2.0","id":1,"result":"0x0"}"#,
                };
                Ok(resp.as_bytes().to_vec())
            })
        }
    }

    #[tokio::test]
    async fn alloy_provider_fails_over_on_429_and_caches_chain_id() {
        let rpc1_calls = Arc::new(AtomicUsize::new(0));
        let rpc2_calls = Arc::new(AtomicUsize::new(0));
        let pool = Arc::new(
            RpcPool::new(
                RpcPoolConfig::from_urls(["https://rpc1.test", "https://rpc2.test"]),
                Arc::new(FailoverMockTransport {
                    rpc1_calls: Arc::clone(&rpc1_calls),
                    rpc2_calls: Arc::clone(&rpc2_calls),
                }),
                Arc::new(NoopMetrics),
                BackoffPolicy::default(),
            )
            .unwrap(),
        );
        let cache = Arc::new(RpcReadCache::new());
        let transport = PoolAlloyTransport::with_pool(pool, Arc::clone(&cache));
        let client = RpcClient::new(transport, false);
        let provider = ProviderBuilder::new().on_client(client);

        let chain_id = provider
            .get_chain_id()
            .await
            .expect("chain id via failover");
        assert_eq!(chain_id, 8453);
        assert_eq!(rpc1_calls.load(Ordering::SeqCst), 1);
        assert_eq!(rpc2_calls.load(Ordering::SeqCst), 1);

        // Second call must hit cache (0 new transport calls).
        let chain_id2 = provider.get_chain_id().await.expect("cached chain id");
        assert_eq!(chain_id2, 8453);
        assert_eq!(rpc2_calls.load(Ordering::SeqCst), 1);
    }
}
