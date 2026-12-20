use crate::error::{Error, Result};
use crate::morrpc::MorRpc;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

use super::types::{blocked_endpoints, ProviderHealth, CIRCUIT_BREAKER_THRESHOLD};

pub struct ProbeTimedResult {
    pub init_ms: Option<u64>,
    pub prompt_ms: Option<u64>,
    pub response: Result<serde_json::Value>,
}

pub struct ProviderClient {
    pub(crate) mor_rpc: MorRpc,
    pub(crate) provider_endpoints: RwLock<HashMap<String, String>>,
    pub(crate) health: RwLock<HashMap<String, ProviderHealth>>,
    pub(crate) provider_pubkeys: RwLock<HashMap<String, String>>,
    pub(crate) session_semaphores: RwLock<HashMap<String, Arc<tokio::sync::Semaphore>>>,
    pub(crate) init_locks: RwLock<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl ProviderClient {
    pub async fn new(private_key: &str, _cache_url: &str) -> Result<Self> {
        let mor_rpc = MorRpc::new(private_key)?;

        let client = Self {
            mor_rpc,
            provider_endpoints: RwLock::new(HashMap::new()),
            health: RwLock::new(HashMap::new()),
            provider_pubkeys: RwLock::new(HashMap::new()),
            session_semaphores: RwLock::new(HashMap::new()),
            init_locks: RwLock::new(HashMap::new()),
        };

        Ok(client)
    }

    pub async fn new_browse_mode(_cache_url: &str) -> Result<Self> {
        // Browse mode has no wallet: a random key a process, never a constant one shared by every copy.
        let mor_rpc = MorRpc::ephemeral();

        let client = Self {
            mor_rpc,
            provider_endpoints: RwLock::new(HashMap::new()),
            health: RwLock::new(HashMap::new()),
            provider_pubkeys: RwLock::new(HashMap::new()),
            session_semaphores: RwLock::new(HashMap::new()),
            init_locks: RwLock::new(HashMap::new()),
        };

        Ok(client)
    }

    pub fn start_background_refresh(self: &Arc<Self>, _interval: std::time::Duration) {}

    pub(crate) async fn get_init_lock(&self, session_id: &str) -> Arc<tokio::sync::Mutex<()>> {
        {
            let locks = self.init_locks.read().await;
            if let Some(lock) = locks.get(session_id) {
                return Arc::clone(lock);
            }
        }
        let mut locks = self.init_locks.write().await;
        Arc::clone(
            locks
                .entry(session_id.to_string())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
        )
    }

    pub async fn snapshot_endpoints(&self) -> HashMap<String, String> {
        self.provider_endpoints.read().await.clone()
    }

    pub async fn refresh_from_marketplace(
        &self,
        marketplace: &crate::marketplace::MarketplaceData,
    ) {
        let blocked = blocked_endpoints();
        let mut endpoints = HashMap::new();
        for provider in &marketplace.providers {
            if provider.endpoint.is_empty() {
                continue;
            }
            let is_blocked = blocked.iter().any(|b| provider.endpoint.contains(b));
            if is_blocked {
                continue;
            }
            endpoints.insert(provider.address.to_lowercase(), provider.endpoint.clone());
        }
        let mut map = self.provider_endpoints.write().await;
        *map = endpoints;
    }

    pub async fn set_endpoint(&self, provider_address: &str, endpoint: &str) {
        let key = provider_address.to_lowercase();
        let mut endpoints = self.provider_endpoints.write().await;
        endpoints.insert(key, endpoint.to_string());
    }

    pub async fn get_endpoint(&self, provider_address: &str) -> Option<String> {
        let key = provider_address.to_lowercase();

        let endpoints = self.provider_endpoints.read().await;
        let result = endpoints.get(&key).cloned().or_else(|| {
            endpoints
                .iter()
                .find(|(k, _)| key.starts_with(k.as_str()) || k.starts_with(key.as_str()))
                .map(|(_, v)| v.clone())
        });
        if result.is_none() {
            tracing::debug!(
                "get_endpoint({}) → None. {} endpoints loaded",
                &key[..key.len().min(16)],
                endpoints.len()
            );
        }
        result
    }

    pub async fn get_any_provider(&self) -> Option<String> {
        let endpoints = self.provider_endpoints.read().await;
        let health = self.health.read().await;
        endpoints
            .keys()
            .find(|addr| !health.get(*addr).is_some_and(|s| s.is_in_blackout()))
            .cloned()
    }

    pub async fn endpoint_count(&self) -> usize {
        self.provider_endpoints.read().await.len()
    }

    pub async fn clear_session_init(&self, session_id: &str) {
        let mut pubkeys = self.provider_pubkeys.write().await;
        pubkeys.remove(session_id);
        drop(pubkeys);
        let mut sems = self.session_semaphores.write().await;
        sems.remove(session_id);
        drop(sems);
        let mut locks = self.init_locks.write().await;
        locks.remove(session_id);
    }

    pub async fn record_success(&self, provider_address: &str) {
        let key = provider_address.to_lowercase();
        let mut health = self.health.write().await;
        if let Some(state) = health.get(&key) {
            if state.consecutive_failures >= CIRCUIT_BREAKER_THRESHOLD {
                tracing::info!(
                    "Provider {} recovered — exiting circuit breaker blackout after {} failures",
                    &key[..key.len().min(12)],
                    state.consecutive_failures,
                );
            }
        }
        health.remove(&key);
    }

    pub async fn record_failure(&self, provider_address: &str) {
        let key = provider_address.to_lowercase();
        let mut health = self.health.write().await;
        let entry = health.entry(key.clone()).or_insert(ProviderHealth {
            consecutive_failures: 0,
            last_failure: Instant::now(),
        });
        entry.consecutive_failures += 1;
        entry.last_failure = Instant::now();

        if entry.consecutive_failures == CIRCUIT_BREAKER_THRESHOLD {
            tracing::warn!(
                "Provider {} entering circuit breaker blackout after {} consecutive failures (blackout: {}s)",
                &key[..key.len().min(12)],
                entry.consecutive_failures,
                entry.blackout_duration().as_secs(),
            );
        }
    }

    pub async fn prompt(
        &self,
        provider_address: &str,
        session_id: &str,
        request: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let endpoint = self.get_endpoint(provider_address).await.ok_or_else(|| {
            Error::sdk(
                "no_endpoint",
                format!("No endpoint for provider {}", provider_address),
            )
        })?;

        let url = if endpoint.starts_with("http") {
            endpoint
        } else {
            format!("http://{}", endpoint)
        };

        tracing::debug!("Sending prompt to provider {} at {}", provider_address, url);

        self.mor_rpc.prompt(&url, session_id, request).await
    }
}
