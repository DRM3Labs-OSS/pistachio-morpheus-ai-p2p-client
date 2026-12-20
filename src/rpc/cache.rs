//! Read-through TTL cache + in-flight request coalescing (singleflight) for
//! Base JSON-RPC reads.
//!
//! Dramatic RPC load reduction for free public endpoints:
//! - `eth_chainId` is cached for 24h (Base chain ID 0x2105 is constant).
//! - `eth_blockNumber` / `eth_gasPrice` / `eth_maxPriorityFeePerGas` / `eth_feeHistory`
//!   are cached for 2s (one Base block).
//! - `eth_getBalance` and mutable `eth_call`s (`balanceOf`, `allowance`,
//!   `getUserStakesOnHold`, `getUserSessions`, `Multicall3.aggregate3`, etc.)
//!   are cached for 4–8s and invalidated immediately after any chain write.
//! - Immutable/slow-changing metadata `eth_call`s (`getModel`, `getBid`) are
//!   cached for 120–300s (invalidated on marketplace hard refresh).
//! - Concurrent callers asking for the exact same `(method, params)` coalesce
//!   onto a single upstream request so UI polling + background loops never
//!   stampede free RPCs.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant};

use drm3_rpc_pool::{ForwardResult, RpcError, RpcPool};
use serde_json::Value;
use sha3::{Digest, Keccak256};
use tokio::sync::broadcast;

/// Whether a JSON-RPC error envelope represents an upstream quota/rate-limit
/// or transient backend failure rather than a deterministic EVM revert.
pub fn is_retryable_rpc_envelope(code: i64, message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    code == -32005
        || code == -32016
        || lower.contains("429")
        || lower.contains("rate limit")
        || lower.contains("over rate")
        || lower.contains("too many requests")
        || lower.contains("usage limit")
        || lower.contains("monthly capacity")
        || lower.contains("capacity limit")
        || lower.contains("limit exceeded")
        || lower.contains("not supported")
        || lower.contains("archive")
        || lower.contains("personal token")
        || lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("no backend")
        || lower.contains("header not found")
        || lower.contains("missing trie node")
}

/// For `eth_sendRawTransaction`, compute the deterministic tx hash from the
/// signed RLP hex payload so an `"already known"` retry succeeds cleanly.
pub fn raw_tx_hash(params: &Value) -> Option<String> {
    let hex_str = params.get(0)?.as_str()?;
    let bytes = hex::decode(hex_str.trim_start_matches("0x")).ok()?;
    let hash = Keccak256::digest(&bytes);
    Some(format!("0x{}", hex::encode(hash)))
}

/// Forward a single JSON-RPC request through `pool`, preserving deterministic
/// EVM revert envelopes (`ForwardResult::Error`) without penalizing healthy
/// endpoints, while failing over on HTTP 429/5xx, transport errors, and
/// JSON-RPC rate-limit envelopes (`-32005`, `"rate limit"`, etc.).
async fn forward_with_failover(
    pool: &RpcPool,
    method: &str,
    params: Value,
) -> std::result::Result<ForwardResult, RpcError> {
    match pool.forward(method, params.clone()).await {
        Ok(ForwardResult::Error {
            code,
            message,
            data,
        }) => {
            if method == "eth_sendRawTransaction"
                && message.to_ascii_lowercase().contains("already known")
            {
                if let Some(tx_hash) = raw_tx_hash(&params) {
                    return Ok(ForwardResult::Result(Value::String(tx_hash)));
                }
            }
            if is_retryable_rpc_envelope(code, &message) {
                // Upstream returned HTTP 200 with a JSON-RPC rate-limit or
                // unsupported-method envelope; fail over via `pool.call` so
                // remaining healthy peers are tried.
                pool.call(method, params).await.map(ForwardResult::Result)
            } else {
                Ok(ForwardResult::Error {
                    code,
                    message,
                    data,
                })
            }
        }
        other => other,
    }
}

const MAX_CACHE_ENTRIES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CacheClass {
    /// Never invalidated by local chain writes (e.g. `eth_chainId`, `getModel`).
    Static,
    /// Invalidated on marketplace refresh (e.g. `getBid`, `getProvider`).
    Marketplace,
    /// Invalidated immediately after any local chain write (`eth_sendRawTransaction`).
    Mutable,
}

#[derive(Debug, Clone)]
struct CacheEntry {
    value: Value,
    expires_at: Instant,
    class: CacheClass,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RpcCacheStats {
    pub hits: u64,
    pub misses: u64,
    pub coalesced: u64,
    pub invalidations: u64,
    pub entries: usize,
}

type InflightResult = std::result::Result<ForwardResult, String>;

/// RAII cleanup guard for singleflight leader entries. If the leader future is
/// cancelled (e.g. via `tokio::time::timeout` or client disconnect) mid-await,
/// `Drop` removes the key from `inflight` and drops the `broadcast::Sender`,
/// immediately waking all subscribed waiters instead of permanently deadlocking.
struct InflightGuard<'a> {
    inflight: &'a Mutex<HashMap<String, broadcast::Sender<InflightResult>>>,
    key: Option<String>,
}

impl<'a> InflightGuard<'a> {
    fn take_sender(&mut self) -> Option<broadcast::Sender<InflightResult>> {
        let key = self.key.take()?;
        self.inflight.lock().ok()?.remove(&key)
    }
}

impl Drop for InflightGuard<'_> {
    fn drop(&mut self) {
        if let Some(key) = self.key.take() {
            if let Ok(mut map) = self.inflight.lock() {
                map.remove(&key);
            }
        }
    }
}

struct Selectors {
    get_model: [u8; 4],
    get_bid: [u8; 4],
    balance_of: [u8; 4],
    allowance: [u8; 4],
    get_stakes_on_hold: [u8; 4],
    get_provider: [u8; 4],
    get_active_providers: [u8; 4],
    get_provider_active_bids: [u8; 4],
    get_user_sessions: [u8; 4],
    get_session: [u8; 4],
    aggregate3: [u8; 4],
}

fn selector_of(sig: &str) -> [u8; 4] {
    let hash = Keccak256::digest(sig.as_bytes());
    [hash[0], hash[1], hash[2], hash[3]]
}

static SELECTORS: LazyLock<Selectors> = LazyLock::new(|| Selectors {
    get_model: selector_of("getModel(bytes32)"),
    get_bid: selector_of("getBid(bytes32)"),
    balance_of: selector_of("balanceOf(address)"),
    allowance: selector_of("allowance(address,address)"),
    get_stakes_on_hold: selector_of("getUserStakesOnHold(address,uint8)"),
    get_provider: selector_of("getProvider(address)"),
    get_active_providers: selector_of("getActiveProviders(uint256,uint256)"),
    get_provider_active_bids: selector_of("getProviderActiveBids(address,uint256,uint256)"),
    get_user_sessions: selector_of("getUserSessions(address,uint256,uint256)"),
    get_session: selector_of("getSession(bytes32)"),
    aggregate3: selector_of("aggregate3((address,bool,bytes)[])"),
});

/// Determine `(ttl, class)` for a JSON-RPC call, or `None` if it must never be
/// cached (e.g. writes, nonces, gas estimates, tx receipts, log scans).
fn classify_call(method: &str, params: &Value) -> Option<(Duration, CacheClass)> {
    match method {
        "eth_chainId" => Some((Duration::from_secs(86_400), CacheClass::Static)),
        "eth_blockNumber" | "eth_gasPrice" | "eth_maxPriorityFeePerGas" | "eth_feeHistory" => {
            Some((Duration::from_secs(2), CacheClass::Mutable))
        }
        "eth_getBalance" => Some((Duration::from_secs(8), CacheClass::Mutable)),
        "eth_call" => classify_eth_call(params),
        _ => None,
    }
}

fn classify_eth_call(params: &Value) -> Option<(Duration, CacheClass)> {
    // Only cache "latest" (or omitted) block tag calls.
    if let Some(tag) = params.get(1).and_then(|v| v.as_str()) {
        if tag != "latest" {
            return None;
        }
    }
    let data = params
        .get(0)
        .and_then(|obj| obj.get("data").or_else(|| obj.get("input")))
        .and_then(|v| v.as_str())?;
    let hex_str = data.strip_prefix("0x").unwrap_or(data);
    if hex_str.len() < 8 {
        return None;
    }
    let mut sel = [0u8; 4];
    hex::decode_to_slice(&hex_str[..8], &mut sel).ok()?;
    let s = &*SELECTORS;
    if sel == s.get_model {
        Some((Duration::from_secs(300), CacheClass::Static))
    } else if sel == s.get_bid {
        Some((Duration::from_secs(120), CacheClass::Marketplace))
    } else if sel == s.get_provider
        || sel == s.get_active_providers
        || sel == s.get_provider_active_bids
    {
        Some((Duration::from_secs(30), CacheClass::Marketplace))
    } else if sel == s.balance_of || sel == s.allowance || sel == s.get_stakes_on_hold {
        Some((Duration::from_secs(8), CacheClass::Mutable))
    } else if sel == s.get_user_sessions || sel == s.get_session || sel == s.aggregate3 {
        Some((Duration::from_secs(4), CacheClass::Mutable))
    } else {
        // Other read-only calls still benefit from brief burst coalescing.
        Some((Duration::from_secs(3), CacheClass::Mutable))
    }
}

pub struct RpcReadCache {
    entries: RwLock<HashMap<String, CacheEntry>>,
    inflight: Mutex<HashMap<String, broadcast::Sender<InflightResult>>>,
    hits: AtomicU64,
    misses: AtomicU64,
    coalesced: AtomicU64,
    invalidations: AtomicU64,
}

impl Default for RpcReadCache {
    fn default() -> Self {
        Self::new()
    }
}

impl RpcReadCache {
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
            inflight: Mutex::new(HashMap::new()),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            coalesced: AtomicU64::new(0),
            invalidations: AtomicU64::new(0),
        }
    }

    /// Execute a JSON-RPC call through `pool` preserving deterministic EVM
    /// revert envelopes (`ForwardResult::Error`), while using TTL caching and
    /// cancel-safe singleflight coalescing for safe read methods.
    pub async fn forward_through(
        &self,
        pool: &RpcPool,
        method: &str,
        params: Value,
    ) -> std::result::Result<ForwardResult, RpcError> {
        if method == "eth_sendRawTransaction" {
            self.invalidate_mutable();
            return forward_with_failover(pool, method, params).await;
        }

        let Some((ttl, class)) = classify_call(method, &params) else {
            return forward_with_failover(pool, method, params).await;
        };

        let key = format!("{}:{}", method, params);
        let now = Instant::now();

        // Fast path: warm cache hit.
        if let Some(val) = self.get_fresh(&key, now) {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return Ok(ForwardResult::Result(val));
        }

        // Singleflight: if an identical call is already in flight, subscribe.
        let maybe_rx = {
            let mut map = self.inflight.lock().unwrap();
            if let Some(tx) = map.get(&key) {
                Some(tx.subscribe())
            } else {
                let (tx, _) = broadcast::channel(1);
                map.insert(key.clone(), tx);
                None
            }
        };

        if let Some(mut rx) = maybe_rx {
            self.coalesced.fetch_add(1, Ordering::Relaxed);
            match rx.recv().await {
                Ok(Ok(fwd)) => return Ok(fwd),
                Ok(Err(msg)) => return Err(RpcError::Config(msg)),
                Err(_) => {
                    // Leader was dropped/cancelled; check cache or fall through.
                    if let Some(val) = self.get_fresh(&key, Instant::now()) {
                        self.hits.fetch_add(1, Ordering::Relaxed);
                        return Ok(ForwardResult::Result(val));
                    }
                    return forward_with_failover(pool, method, params).await;
                }
            }
        }

        let mut guard = InflightGuard {
            inflight: &self.inflight,
            key: Some(key.clone()),
        };

        self.misses.fetch_add(1, Ordering::Relaxed);
        let result = forward_with_failover(pool, method, params).await;

        // Remove our inflight entry and notify waiters (Drop guard handles cancellation).
        let tx = guard.take_sender();
        match &result {
            Ok(ForwardResult::Result(val)) => {
                self.insert(key, val.clone(), ttl, class);
                if let Some(tx) = tx {
                    let _ = tx.send(Ok(ForwardResult::Result(val.clone())));
                }
            }
            Ok(err_fwd @ ForwardResult::Error { .. }) => {
                // Never cache deterministic EVM reverts, but relay verbatim to waiters.
                if let Some(tx) = tx {
                    let _ = tx.send(Ok(err_fwd.clone()));
                }
            }
            Err(e) => {
                if let Some(tx) = tx {
                    let _ = tx.send(Err(e.to_string()));
                }
            }
        }
        result
    }

    /// Execute a JSON-RPC call through `pool`, using TTL caching and in-flight
    /// singleflight coalescing for safe read methods. Deterministic JSON-RPC
    /// error envelopes map to `RpcError::JsonRpc` without penalizing peers.
    pub async fn call_through(
        &self,
        pool: &RpcPool,
        method: &str,
        params: Value,
    ) -> std::result::Result<Value, RpcError> {
        match self.forward_through(pool, method, params).await? {
            ForwardResult::Result(val) => Ok(val),
            ForwardResult::Error { code, message, .. } => Err(RpcError::JsonRpc {
                endpoint: "<pool>".to_string(),
                code,
                message,
            }),
        }
    }

    fn get_fresh(&self, key: &str, now: Instant) -> Option<Value> {
        let guard = self.entries.read().unwrap();
        let entry = guard.get(key)?;
        if entry.expires_at > now {
            Some(entry.value.clone())
        } else {
            None
        }
    }

    fn insert(&self, key: String, value: Value, ttl: Duration, class: CacheClass) {
        let now = Instant::now();
        let mut guard = self.entries.write().unwrap();
        if guard.len() >= MAX_CACHE_ENTRIES {
            guard.retain(|_, v| v.expires_at > now);
            if guard.len() >= MAX_CACHE_ENTRIES {
                guard.clear();
            }
        }
        guard.insert(
            key,
            CacheEntry {
                value,
                expires_at: now + ttl,
                class,
            },
        );
    }

    /// Clear all mutable entries (balances, sessions, head block, gas).
    /// Called automatically on `eth_sendRawTransaction` and after writes.
    pub fn invalidate_mutable(&self) {
        let mut guard = self.entries.write().unwrap();
        guard.retain(|_, e| e.class != CacheClass::Mutable);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
    }

    /// Clear mutable + marketplace entries (e.g. on marketplace hard refresh).
    pub fn invalidate_all_dynamic(&self) {
        let mut guard = self.entries.write().unwrap();
        guard.retain(|_, e| e.class == CacheClass::Static);
        self.invalidations.fetch_add(1, Ordering::Relaxed);
    }

    pub fn stats(&self) -> RpcCacheStats {
        let now = Instant::now();
        let entries = self
            .entries
            .read()
            .unwrap()
            .values()
            .filter(|e| e.expires_at > now)
            .count();
        RpcCacheStats {
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            coalesced: self.coalesced.load(Ordering::Relaxed),
            invalidations: self.invalidations.load(Ordering::Relaxed),
            entries,
        }
    }
}

/// Process-wide read cache shared across `ContractClient`, `SigningContractClient`,
/// `PoolAlloyTransport`, and `pistachio rpc-proxy`.
pub fn shared_read_cache() -> Arc<RpcReadCache> {
    static CACHE: LazyLock<Arc<RpcReadCache>> = LazyLock::new(|| Arc::new(RpcReadCache::new()));
    Arc::clone(&CACHE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use drm3_rpc_pool::{BackoffPolicy, NoopMetrics, RpcPoolConfig, Transport};
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::atomic::AtomicUsize;

    struct CountingTransport {
        calls: Arc<AtomicUsize>,
        delay: Duration,
    }

    impl Transport for CountingTransport {
        fn post_json<'life0, 'life1, 'async_trait>(
            &'life0 self,
            _url: &'life1 str,
            _body: Vec<u8>,
        ) -> Pin<Box<dyn Future<Output = std::result::Result<Vec<u8>, String>> + Send + 'async_trait>>
        where
            'life0: 'async_trait,
            'life1: 'async_trait,
            Self: 'async_trait,
        {
            let calls = Arc::clone(&self.calls);
            let delay = self.delay;
            Box::pin(async move {
                calls.fetch_add(1, Ordering::SeqCst);
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                Ok(br#"{"jsonrpc":"2.0","id":1,"result":"0x2105"}"#.to_vec())
            })
        }
    }

    #[tokio::test]
    async fn caches_chain_id_and_coalesces_concurrent_requests() {
        let calls = Arc::new(AtomicUsize::new(0));
        let transport = Arc::new(CountingTransport {
            calls: Arc::clone(&calls),
            delay: Duration::from_millis(40),
        });
        let pool = Arc::new(
            RpcPool::new(
                RpcPoolConfig::from_urls(["https://mock.local"]),
                transport,
                Arc::new(NoopMetrics),
                BackoffPolicy::default(),
            )
            .unwrap(),
        );
        let cache = Arc::new(RpcReadCache::new());

        // Fire 8 concurrent eth_chainId calls — only 1 should hit transport.
        let mut handles = Vec::new();
        for _ in 0..8 {
            let p = Arc::clone(&pool);
            let c = Arc::clone(&cache);
            handles.push(tokio::spawn(async move {
                c.call_through(&p, "eth_chainId", serde_json::json!([]))
                    .await
                    .unwrap()
            }));
        }
        for h in handles {
            assert_eq!(h.await.unwrap(), serde_json::json!("0x2105"));
        }
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "singleflight must coalesce"
        );

        // Subsequent call must be served straight from cache.
        let again = cache
            .call_through(&pool, "eth_chainId", serde_json::json!([]))
            .await
            .unwrap();
        assert_eq!(again, serde_json::json!("0x2105"));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "warm hit must not call RPC"
        );
        assert!(cache.stats().hits >= 1);
        assert!(cache.stats().coalesced >= 1);
    }

    #[tokio::test]
    async fn invalidates_mutable_entries_on_write() {
        let calls = Arc::new(AtomicUsize::new(0));
        let transport = Arc::new(CountingTransport {
            calls: Arc::clone(&calls),
            delay: Duration::ZERO,
        });
        let pool = RpcPool::new(
            RpcPoolConfig::from_urls(["https://mock.local"]),
            transport,
            Arc::new(NoopMetrics),
            BackoffPolicy::default(),
        )
        .unwrap();
        let cache = RpcReadCache::new();

        let p = serde_json::json!(["0x0000000000000000000000000000000000000001", "latest"]);
        let _ = cache
            .call_through(&pool, "eth_getBalance", p.clone())
            .await
            .unwrap();
        let _ = cache
            .call_through(&pool, "eth_getBalance", p.clone())
            .await
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // Sending a raw tx invalidates mutable reads immediately.
        let _ = cache
            .call_through(&pool, "eth_sendRawTransaction", serde_json::json!(["0x00"]))
            .await
            .unwrap();
        let _ = cache
            .call_through(&pool, "eth_getBalance", p)
            .await
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn singleflight_leader_cancellation_does_not_deadlock_waiters_or_future_calls() {
        let calls = Arc::new(AtomicUsize::new(0));
        let transport = Arc::new(CountingTransport {
            calls: Arc::clone(&calls),
            delay: Duration::from_millis(120),
        });
        let pool = Arc::new(
            RpcPool::new(
                RpcPoolConfig::from_urls(["https://mock.local"]),
                transport,
                Arc::new(NoopMetrics),
                BackoffPolicy::default(),
            )
            .unwrap(),
        );
        let cache = Arc::new(RpcReadCache::new());

        // Leader starts and is cancelled after 20ms (mid-await).
        let p_leader = Arc::clone(&pool);
        let c_leader = Arc::clone(&cache);
        let leader_res = tokio::time::timeout(
            Duration::from_millis(20),
            c_leader.call_through(&p_leader, "eth_blockNumber", serde_json::json!([])),
        )
        .await;
        assert!(leader_res.is_err(), "leader should time out and drop");

        // Subsequent caller for the exact same key MUST NOT deadlock!
        let p_next = Arc::clone(&pool);
        let c_next = Arc::clone(&cache);
        let next_res = tokio::time::timeout(
            Duration::from_millis(500),
            c_next.call_through(&p_next, "eth_blockNumber", serde_json::json!([])),
        )
        .await
        .expect("subsequent call must not deadlock after leader cancellation")
        .expect("subsequent call must succeed");
        assert_eq!(next_res, serde_json::json!("0x2105"));
    }

    struct RevertingMockTransport {
        peer1_calls: Arc<AtomicUsize>,
        peer2_calls: Arc<AtomicUsize>,
    }

    impl Transport for RevertingMockTransport {
        fn post_json<'life0, 'life1, 'async_trait>(
            &'life0 self,
            url: &'life1 str,
            _body: Vec<u8>,
        ) -> Pin<Box<dyn Future<Output = std::result::Result<Vec<u8>, String>> + Send + 'async_trait>>
        where
            'life0: 'async_trait,
            'life1: 'async_trait,
            Self: 'async_trait,
        {
            let is_p1 = url.contains("peer1");
            let p1 = Arc::clone(&self.peer1_calls);
            let p2 = Arc::clone(&self.peer2_calls);
            Box::pin(async move {
                if is_p1 {
                    p1.fetch_add(1, Ordering::SeqCst);
                } else {
                    p2.fetch_add(1, Ordering::SeqCst);
                }
                Ok(br#"{"jsonrpc":"2.0","id":1,"error":{"code":3,"message":"execution reverted","data":"0x63e209ea"}}"#.to_vec())
            })
        }
    }

    #[tokio::test]
    async fn reverting_eth_call_preserves_revert_payload_without_poisoning_peers() {
        let p1_calls = Arc::new(AtomicUsize::new(0));
        let p2_calls = Arc::new(AtomicUsize::new(0));
        let pool = RpcPool::new(
            RpcPoolConfig::from_urls(["https://peer1.test", "https://peer2.test"]),
            Arc::new(RevertingMockTransport {
                peer1_calls: Arc::clone(&p1_calls),
                peer2_calls: Arc::clone(&p2_calls),
            }),
            Arc::new(NoopMetrics),
            BackoffPolicy::default(),
        )
        .unwrap();
        let cache = RpcReadCache::new();
        let params = serde_json::json!([
            {"to": "0x6aBE1d282f72B474E54527D93b979A4f64d3030a", "data": "0x12345678"},
            "latest"
        ]);

        let fwd = cache
            .forward_through(&pool, "eth_call", params)
            .await
            .expect("deterministic revert must return Ok(ForwardResult::Error)");
        match fwd {
            ForwardResult::Error {
                code,
                message,
                data,
            } => {
                assert_eq!(code, 3);
                assert_eq!(message, "execution reverted");
                assert_eq!(data, Some(serde_json::json!("0x63e209ea")));
            }
            other => panic!("expected ForwardResult::Error, got {:?}", other),
        }

        assert_eq!(p1_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            p2_calls.load(Ordering::SeqCst),
            0,
            "deterministic EVM revert must NOT retry across remaining peers"
        );
        assert_eq!(
            pool.status()[0].health.consecutive_failures,
            0,
            "deterministic EVM revert must NOT penalize healthy peer"
        );
    }
}
