use std::collections::HashMap as StdHashMap;
use std::sync::Arc;
use std::sync::RwLock;
use std::time::{Duration, Instant as StdInstant};

use drm3_rpc_pool::{
    BackoffPolicy, NoopMetrics, ReqwestTransport, RpcCapability, RpcEndpoint as BaseRpcEndpoint,
    RpcPool as BasePool, RpcPoolConfig,
};

use super::pool::DEFAULT_RPC_ENDPOINTS;

pub fn config_from_urls<I, S>(urls: I) -> RpcPoolConfig
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    RpcPoolConfig::from_urls(urls)
}

/// Client-side rate limit applied to each free public peer so no single
/// endpoint gets hammered into HTTP 429; overflow spills immediately to peers.
const FREE_PEER_MAX_RPS: u32 = 4;
/// Soft concurrency cap per free public peer so parallel bursts fan out across
/// the full free fleet instead of piling onto one host.
const FREE_PEER_MAX_IN_FLIGHT: u32 = 2;
/// Per-attempt HTTP timeout so wedged public endpoints fail over quickly.
const DEFAULT_REQUEST_TIMEOUT_MS: u64 = 12_000;

/// Returns `true` for loopback/local test RPC URLs so unit/integration tests
/// pointing at an in-process mock RPC never spill out to Base mainnet.
pub fn is_local_rpc_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://127.0.0.1")
        || lower.starts_with("http://localhost")
        || lower.starts_with("http://[::1]")
}

fn default_capabilities_for(url: &str) -> Vec<RpcCapability> {
    // Empirically verified on Base mainnet: these hosts either return HTTP 429
    // or RPC errors on `eth_getLogs` while serving reads and EIP-1559 writes cleanly.
    let no_logs = matches!(
        url,
        "https://mainnet.base.org"
            | "https://base-pokt.nodies.app"
            | "https://base-mainnet.public.blastapi.io"
            | "https://base.merkle.io"
    );
    if !no_logs {
        // Empty capability list in `drm3-rpc-pool` means "supports all methods",
        // including `eth_getLogs`, `eth_feeHistory`, `eth_maxPriorityFeePerGas`,
        // `eth_blobBaseFee`, `eth_getBlockByNumber`, `eth_getCode`, etc.
        return Vec::new();
    }
    // Explicit allowlist for no-logs peers: include every standard read, write,
    // and EIP-1559 fee-estimation method while excluding `EthGetLogs`.
    vec![
        RpcCapability::EthCall,
        RpcCapability::EthBlockNumber,
        RpcCapability::EthChainId,
        RpcCapability::EthGetBalance,
        RpcCapability::EthGetTransactionReceipt,
        RpcCapability::EthGetTransactionCount,
        RpcCapability::EthSendRawTransaction,
        RpcCapability::EthEstimateGas,
        RpcCapability::EthGasPrice,
        RpcCapability::Other("eth_feeHistory".to_string()),
        RpcCapability::Other("eth_maxPriorityFeePerGas".to_string()),
        RpcCapability::Other("eth_blobBaseFee".to_string()),
        RpcCapability::Other("eth_getBlockByNumber".to_string()),
        RpcCapability::Other("eth_getBlockByHash".to_string()),
        RpcCapability::Other("eth_getTransactionByHash".to_string()),
        RpcCapability::Other("eth_getCode".to_string()),
        RpcCapability::Other("eth_getStorageAt".to_string()),
        RpcCapability::Other("net_version".to_string()),
        RpcCapability::Other("web3_clientVersion".to_string()),
    ]
}

fn append_free_peers(endpoints: &mut Vec<BaseRpcEndpoint>, peer_priority: u32) {
    for url in DEFAULT_RPC_ENDPOINTS {
        if endpoints.iter().any(|e| e.url == *url) {
            continue;
        }
        endpoints.push(BaseRpcEndpoint {
            label: Some(default_label(url).to_string()),
            priority: peer_priority,
            capabilities: default_capabilities_for(url),
            max_rps: Some(FREE_PEER_MAX_RPS),
            max_in_flight: Some(FREE_PEER_MAX_IN_FLIGHT),
            ..BaseRpcEndpoint::new((*url).to_string())
        });
    }
}

pub fn config_default_with_override(user_rpc: Option<&str>) -> RpcPoolConfig {
    let mut endpoints: Vec<BaseRpcEndpoint> = Vec::new();
    let mut priority: u32 = 0;

    let env_urls = parse_env_override().unwrap_or_default();
    for url in &env_urls {
        if url.trim().is_empty() {
            continue;
        }
        endpoints.push(BaseRpcEndpoint {
            label: Some("env".into()),
            priority,
            capabilities: vec![],
            max_rps: None,
            ..BaseRpcEndpoint::new(url.clone())
        });
        priority += 1;
    }

    if let Some(extra) = user_rpc {
        if !extra.trim().is_empty() && endpoints.iter().all(|e| e.url != extra) {
            endpoints.push(BaseRpcEndpoint {
                label: Some("byo".into()),
                priority,
                capabilities: vec![],
                max_rps: None,
                ..BaseRpcEndpoint::new(extra.to_string())
            });
            priority += 1;
        }
    }

    // All free default endpoints share equal `peer_priority` so drm3-rpc-pool
    // spreads concurrent calls across the full fleet (least in-flight + max_rps)
    // instead of exhausting endpoint #0 before touching #1..#9.
    append_free_peers(&mut endpoints, priority);

    RpcPoolConfig {
        request_timeout_ms: Some(DEFAULT_REQUEST_TIMEOUT_MS),
        endpoints,
        ..Default::default()
    }
}

/// Build the effective runtime pool config honoring Settings > RPC (`RpcStore`),
/// then `BASE_RPC_URLS`, with the verified free Base peers always appended at a
/// lower failover tier so a single rate-limited custom endpoint never stalls
/// reads or writes.
pub fn config_effective(user_rpc: Option<&str>) -> RpcPoolConfig {
    if let Some(url) = user_rpc.filter(|u| is_local_rpc_url(u)) {
        return RpcPoolConfig {
            request_timeout_ms: Some(DEFAULT_REQUEST_TIMEOUT_MS),
            endpoints: vec![BaseRpcEndpoint::new(url.to_string())],
            ..Default::default()
        };
    }

    if let Ok(store) = crate::rpc_store::RpcStore::open() {
        if let Ok(saved) = store.list() {
            if !saved.is_empty() {
                let mut endpoints: Vec<BaseRpcEndpoint> =
                    saved.into_iter().map(BaseRpcEndpoint::from).collect();
                let failover_tier = endpoints
                    .iter()
                    .map(|e| e.priority)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(100);
                append_free_peers(&mut endpoints, failover_tier);
                return RpcPoolConfig {
                    request_timeout_ms: Some(DEFAULT_REQUEST_TIMEOUT_MS),
                    endpoints,
                    ..Default::default()
                };
            }
        }
    }

    config_default_with_override(user_rpc)
}

fn default_label(url: &str) -> &'static str {
    match url {
        "https://base-rpc.publicnode.com" => "publicnode",
        "https://base.drpc.org" => "drpc",
        "https://mainnet.base.org" => "base-public",
        "https://1rpc.io/base" => "1rpc",
        "https://base.gateway.tenderly.co" => "tenderly",
        "https://base.public.blockpi.network/v1/rpc/public" => "blockpi",
        "https://8453.rpc.thirdweb.com" => "thirdweb",
        "https://base-pokt.nodies.app" => "nodies",
        "https://base-mainnet.public.blastapi.io" => "blast",
        "https://base.merkle.io" => "merkle",
        _ => "custom",
    }
}

pub fn build_async_pool(config: RpcPoolConfig) -> Arc<BasePool> {
    let timeout = Duration::from_millis(
        config
            .request_timeout_ms
            .unwrap_or(DEFAULT_REQUEST_TIMEOUT_MS),
    );
    let pool = BasePool::new(
        config,
        Arc::new(ReqwestTransport::with_timeout(timeout)),
        Arc::new(NoopMetrics),
        BackoffPolicy::default(),
    )
    .expect("valid RpcPoolConfig");
    Arc::new(pool)
}

static SHARED_POOL: std::sync::LazyLock<RwLock<Arc<BasePool>>> =
    std::sync::LazyLock::new(|| RwLock::new(build_async_pool(config_effective(None))));

/// Returns the process-wide shared Base RPC pool (preserving learned health,
/// cooldowns, and rate-limiter buckets across all clients and background tasks).
pub fn shared_pool() -> Arc<BasePool> {
    Arc::clone(&SHARED_POOL.read().unwrap())
}

/// Rebuild the process-wide shared pool from current `RpcStore` / env / defaults.
/// Called when Settings > RPC is saved so changes take effect immediately.
pub fn reload_shared_pool() {
    let fresh = build_async_pool(config_effective(None));
    *SHARED_POOL.write().unwrap() = fresh;
    WRITE_RPC_HEALTH.write().unwrap().clear();
    crate::rpc::cache::shared_read_cache().invalidate_all_dynamic();
    crate::alerts::clear("rpc_rate_limit");
    tracing::info!("Reloaded shared Base RPC pool from updated settings");
}

/// Return an isolated pool for loopback/mock test URLs, a custom-primary pool
/// (with free peers as failover) for explicit non-default URLs not already in
/// the shared pool, or the shared global pool for default/configured Base URLs.
pub fn pool_for_url(rpc_url: &str) -> Arc<BasePool> {
    let trimmed = rpc_url.trim();
    if is_local_rpc_url(trimmed) {
        return build_async_pool(config_effective(Some(trimmed)));
    }
    let shared = shared_pool();
    if trimmed.is_empty()
        || DEFAULT_RPC_ENDPOINTS.contains(&trimmed)
        || shared.endpoints().iter().any(|e| e.url == trimmed)
    {
        shared
    } else {
        build_async_pool(config_default_with_override(Some(trimmed)))
    }
}

/// Execute a JSON-RPC call through the process-wide shared pool + read cache.
pub async fn call_shared_cached(
    method: &str,
    params: serde_json::Value,
) -> std::result::Result<serde_json::Value, drm3_rpc_pool::RpcError> {
    let pool = shared_pool();
    crate::rpc::cache::shared_read_cache()
        .call_through(&pool, method, params)
        .await
}

pub fn parse_env_override() -> Option<Vec<String>> {
    if let Ok(list) = std::env::var("BASE_RPC_URLS") {
        let urls: Vec<String> = list
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !urls.is_empty() {
            return Some(urls);
        }
    }
    None
}

pub fn preferred_rpc_url() -> String {
    parse_env_override()
        .and_then(|v| v.into_iter().next())
        .unwrap_or_else(|| DEFAULT_RPC_ENDPOINTS[0].to_string())
}

const WRITE_RPC_COOLDOWN: Duration = Duration::from_secs(60);

static WRITE_RPC_HEALTH: std::sync::LazyLock<RwLock<StdHashMap<String, StdInstant>>> =
    std::sync::LazyLock::new(|| RwLock::new(StdHashMap::new()));

fn write_rpc_candidates() -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    // Respect user-saved Settings > RPC order first so live updates apply without restart.
    if let Ok(store) = crate::rpc_store::RpcStore::open() {
        if let Ok(saved) = store.list() {
            for ep in saved {
                if !ep.url.is_empty() && !urls.iter().any(|u| u == &ep.url) {
                    urls.push(ep.url);
                }
            }
        }
    }
    if let Some(env_urls) = parse_env_override() {
        for url in env_urls {
            if !urls.iter().any(|u| u == &url) {
                urls.push(url);
            }
        }
    }
    for default in DEFAULT_RPC_ENDPOINTS {
        if !urls.iter().any(|u| u == *default) {
            urls.push(default.to_string());
        }
    }
    if urls.is_empty() {
        urls = DEFAULT_RPC_ENDPOINTS
            .iter()
            .map(|s| s.to_string())
            .collect();
    }
    urls
}

pub fn next_write_rpc() -> String {
    let urls = write_rpc_candidates();

    let health = WRITE_RPC_HEALTH.read().unwrap();
    for url in &urls {
        if let Some(failed_at) = health.get(url.as_str()) {
            if failed_at.elapsed() < WRITE_RPC_COOLDOWN {
                continue;
            }
        }
        return url.clone();
    }
    drop(health);

    tracing::warn!("All write RPCs in cooldown, resetting health");
    WRITE_RPC_HEALTH.write().unwrap().clear();
    urls.first()
        .cloned()
        .unwrap_or_else(|| DEFAULT_RPC_ENDPOINTS[0].to_string())
}

pub fn mark_write_rpc_failed(url: &str) {
    tracing::warn!("Write RPC demoted for 60s: {}", &url[..url.len().min(40)]);
    WRITE_RPC_HEALTH
        .write()
        .unwrap()
        .insert(url.to_string(), StdInstant::now());

    let all_down = {
        let health = WRITE_RPC_HEALTH.read().unwrap();
        let urls = write_rpc_candidates();
        urls.iter().all(|u| {
            health
                .get(u.as_str())
                .map_or(false, |t| t.elapsed() < WRITE_RPC_COOLDOWN)
        })
    };
    if all_down {
        crate::alerts::set(
            "rpc_rate_limit",
            crate::alerts::AlertSeverity::Critical,
            "Blockchain RPC Rate Limited",
            "All configured free Base RPC endpoints are temporarily cooling down. Pistachio will retry automatically in 60s, or you can add custom endpoints under Settings > RPC.",
        );
    }
}

pub fn mark_write_rpc_success(url: &str) {
    WRITE_RPC_HEALTH.write().unwrap().remove(url);
    crate::alerts::clear("rpc_rate_limit");
}

#[cfg(test)]
mod tests;
