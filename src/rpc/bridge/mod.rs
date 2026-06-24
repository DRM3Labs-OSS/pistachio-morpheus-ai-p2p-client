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

    let all_caps = vec![
        RpcCapability::EthCall,
        RpcCapability::EthBlockNumber,
        RpcCapability::EthChainId,
        RpcCapability::EthGetBalance,
        RpcCapability::EthGetTransactionReceipt,
        RpcCapability::EthGetTransactionCount,
        RpcCapability::EthSendRawTransaction,
        RpcCapability::EthEstimateGas,
        RpcCapability::EthGasPrice,
        RpcCapability::EthGetLogs,
    ];
    for url in DEFAULT_RPC_ENDPOINTS {
        if endpoints.iter().any(|e| e.url == *url) {
            continue;
        }
        endpoints.push(BaseRpcEndpoint {
            label: Some(default_label(url).to_string()),
            priority,
            capabilities: all_caps.clone(),
            max_rps: None,
            ..BaseRpcEndpoint::new((*url).to_string())
        });
        priority += 1;
    }

    RpcPoolConfig {
        endpoints,
        ..Default::default()
    }
}

fn default_label(url: &str) -> &'static str {
    match url {
        "https://base.llamarpc.com" => "llamarpc",
        "https://base-rpc.publicnode.com" => "publicnode",
        "https://base.drpc.org" => "drpc",
        "https://mainnet.base.org" => "base-public",
        "https://1rpc.io/base" => "1rpc",
        "https://base.meowrpc.com" => "meowrpc",
        "https://rpc.ankr.com/base" => "ankr",
        "https://base.gateway.tenderly.co" => "tenderly",
        _ => "custom",
    }
}

pub fn build_async_pool(config: RpcPoolConfig) -> Arc<BasePool> {
    let pool = BasePool::new(
        config,
        Arc::new(ReqwestTransport::new()),
        Arc::new(NoopMetrics),
        BackoffPolicy::default(),
    )
    .expect("valid RpcPoolConfig");
    Arc::new(pool)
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

pub fn next_write_rpc() -> String {
    let mut urls: Vec<String> = parse_env_override().unwrap_or_default();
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
        let mut urls: Vec<String> = parse_env_override().unwrap_or_default();
        for default in DEFAULT_RPC_ENDPOINTS {
            if !urls.iter().any(|u| u == *default) {
                urls.push(default.to_string());
            }
        }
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
            "All configured RPC endpoints are failing. Staking, session closes, and chain writes are unavailable. Check your Alchemy plan or add additional RPC endpoints.",
        );
    }
}

pub fn mark_write_rpc_success(url: &str) {
    WRITE_RPC_HEALTH.write().unwrap().remove(url);
    crate::alerts::clear("rpc_rate_limit");
}

#[cfg(test)]
mod tests;
