use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::RwLock;
use std::time::{Duration, Instant};
use tracing::info;

use super::bridge::parse_env_override;

/// Verified zero-cost, zero-API-key Base mainnet (chainId 8453) public RPCs.
/// Ordered with full-capability (`eth_getLogs` + Multicall3) endpoints first,
/// followed by fast read/write endpoints whose `eth_getLogs` is rate-limited
/// or disabled (capability-routed by `drm3-rpc-pool`).
pub const DEFAULT_RPC_ENDPOINTS: &[&str] = &[
    "https://base-rpc.publicnode.com",
    "https://base.drpc.org",
    "https://1rpc.io/base",
    "https://base.gateway.tenderly.co",
    "https://base.public.blockpi.network/v1/rpc/public",
    "https://8453.rpc.thirdweb.com",
    "https://mainnet.base.org",
    "https://base-pokt.nodies.app",
    "https://base-mainnet.public.blastapi.io",
    "https://base.merkle.io",
];

#[derive(Debug)]
struct LegacyEndpoint {
    url: String,
    failures: AtomicUsize,
    last_failure: RwLock<Option<Instant>>,
    is_user_provided: bool,
}

impl LegacyEndpoint {
    fn new(url: String, is_user_provided: bool) -> Self {
        Self {
            url,
            failures: AtomicUsize::new(0),
            last_failure: RwLock::new(None),
            is_user_provided,
        }
    }

    fn is_available(&self) -> bool {
        const MAX_CONSECUTIVE_FAILURES: u32 = 2;
        const FAILURE_COOLDOWN: Duration = Duration::from_secs(30);

        let failures = self.failures.load(Ordering::Relaxed);
        if failures < MAX_CONSECUTIVE_FAILURES as usize {
            return true;
        }
        if let Some(last_failure) = *self.last_failure.read().unwrap() {
            if last_failure.elapsed() > FAILURE_COOLDOWN {
                self.failures.store(0, Ordering::Relaxed);
                return true;
            }
        }
        false
    }

    fn mark_success(&self) {
        self.failures.store(0, Ordering::Relaxed);
    }

    fn mark_failure(&self) {
        self.failures.fetch_add(1, Ordering::Relaxed);
        *self.last_failure.write().unwrap() = Some(Instant::now());
    }
}

#[derive(Debug)]
pub struct RpcPool {
    endpoints: Vec<Arc<LegacyEndpoint>>,
    current_index: AtomicUsize,
}

impl RpcPool {
    pub fn new(user_rpc: Option<String>) -> Self {
        let mut endpoints: Vec<Arc<LegacyEndpoint>> = Vec::new();

        for url in parse_env_override().unwrap_or_default() {
            if !url.trim().is_empty() && endpoints.iter().all(|e| e.url != url) {
                endpoints.push(Arc::new(LegacyEndpoint::new(url, true)));
            }
        }

        if let Some(rpc) = user_rpc {
            if !rpc.trim().is_empty() && endpoints.iter().all(|e| e.url != rpc) {
                endpoints.push(Arc::new(LegacyEndpoint::new(rpc, true)));
            }
        }

        for url in DEFAULT_RPC_ENDPOINTS {
            if endpoints.iter().all(|e| e.url != *url) {
                endpoints.push(Arc::new(LegacyEndpoint::new(url.to_string(), false)));
            }
        }

        info!(
            "Base RPC pool initialized with {} endpoints (priority order; first-success-wins)",
            endpoints.len()
        );

        Self {
            endpoints,
            current_index: AtomicUsize::new(0),
        }
    }

    pub fn with_urls(urls: Vec<String>) -> Self {
        let endpoints = urls
            .into_iter()
            .map(|url| Arc::new(LegacyEndpoint::new(url, false)))
            .collect();
        Self {
            endpoints,
            current_index: AtomicUsize::new(0),
        }
    }

    pub fn current_url(&self) -> &str {
        let idx = self.current_index.load(Ordering::Relaxed);
        &self.endpoints[idx].url
    }

    pub fn get_available_url(&self) -> (&str, bool) {
        let current_idx = self.current_index.load(Ordering::Relaxed);

        if self.endpoints[current_idx].is_available() {
            return (&self.endpoints[current_idx].url, false);
        }

        for i in 1..self.endpoints.len() {
            let idx = (current_idx + i) % self.endpoints.len();
            if self.endpoints[idx].is_available() {
                self.current_index.store(idx, Ordering::Relaxed);
                let new_url = &self.endpoints[idx].url;
                info!(
                    "Switched Base RPC endpoint: {} -> {}",
                    self.endpoints[current_idx].url, new_url
                );
                return (new_url, true);
            }
        }

        tracing::warn!("All Base RPC endpoints exhausted; resetting to first");
        for endpoint in &self.endpoints {
            endpoint.failures.store(0, Ordering::Relaxed);
        }
        self.current_index.store(0, Ordering::Relaxed);
        (&self.endpoints[0].url, true)
    }

    pub fn mark_success(&self) {
        let idx = self.current_index.load(Ordering::Relaxed);
        self.endpoints[idx].mark_success();
    }

    pub fn mark_failure(&self) -> Option<&str> {
        const MAX_CONSECUTIVE_FAILURES: usize = 2;

        let idx = self.current_index.load(Ordering::Relaxed);
        let endpoint = &self.endpoints[idx];

        endpoint.mark_failure();
        let failures = endpoint.failures.load(Ordering::Relaxed);

        tracing::warn!(
            "Base RPC endpoint {} failed ({}/{})",
            endpoint.url,
            failures,
            MAX_CONSECUTIVE_FAILURES
        );

        if failures >= MAX_CONSECUTIVE_FAILURES {
            let (new_url, switched) = self.get_available_url();
            if switched {
                return Some(new_url);
            }
        }

        None
    }

    pub fn status(&self) -> Vec<RpcEndpointStatus> {
        let current_idx = self.current_index.load(Ordering::Relaxed);
        self.endpoints
            .iter()
            .enumerate()
            .map(|(i, e)| RpcEndpointStatus {
                url: e.url.clone(),
                failures: e.failures.load(Ordering::Relaxed) as u32,
                is_current: i == current_idx,
                is_available: e.is_available(),
                is_user_provided: e.is_user_provided,
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.endpoints.len()
    }

    pub fn is_empty(&self) -> bool {
        self.endpoints.is_empty()
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RpcEndpointStatus {
    pub url: String,
    pub failures: u32,
    pub is_current: bool,
    pub is_available: bool,
    pub is_user_provided: bool,
}

impl Default for RpcPool {
    fn default() -> Self {
        Self::new(None)
    }
}
