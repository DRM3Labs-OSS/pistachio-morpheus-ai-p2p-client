use crate::error::{Error, Result};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::info;

use super::types::{format_minutes, Bid, MarketplaceData, Provider};

pub(super) const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(300);

pub struct MarketplaceCache {
    pub(super) data: RwLock<MarketplaceData>,
    pub(super) last_refresh: RwLock<Option<Instant>>,
    pub(super) last_error: RwLock<Option<String>>,
    pub(super) cache_url: String,
}

impl MarketplaceCache {
    pub fn new(cache_url: &str) -> Self {
        info!(cache_url = %cache_url, "Marketplace cache initialised");

        Self {
            data: RwLock::new(MarketplaceData::default()),
            last_refresh: RwLock::new(None),
            last_error: RwLock::new(None),
            cache_url: cache_url.to_string(),
        }
    }

    pub async fn load(&self) -> Result<()> {
        self.load_inner().await
    }

    pub async fn hard_refresh(&self) -> Result<()> {
        self.load_inner().await
    }

    /// Load marketplace data directly from Base-chain contracts via RPC. The
    /// chain is the source of truth — providers, bids, and model names all come
    /// from on-chain reads.
    async fn load_inner(&self) -> Result<()> {
        let rpc_url = crate::rpc::preferred_rpc_url();
        let contracts = match crate::contracts::ContractClient::new(&rpc_url).await {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("Marketplace: RPC client failed: {}", e);
                *self.last_error.write().await = Some(msg.clone());
                return Err(Error::sdk("marketplace", msg));
            }
        };
        match self.load_from_rpc(&contracts).await {
            Ok(()) => {
                *self.last_error.write().await = None;
                Ok(())
            }
            Err(e) => {
                let msg = format!("Marketplace: RPC load failed: {}", e);
                *self.last_error.write().await = Some(msg.clone());
                Err(Error::sdk("marketplace", msg))
            }
        }
    }

    pub async fn load_from_rpc(&self, contracts: &crate::contracts::ContractClient) -> Result<()> {
        use std::time::Instant;
        let start = Instant::now();

        let provider_addresses = contracts.get_providers(0, 256).await.map_err(|e| {
            Error::sdk(
                "marketplace",
                format!("Failed to enumerate providers: {}", e),
            )
        })?;

        tracing::info!(
            "Marketplace RPC: found {} providers, loading bids...",
            provider_addresses.len()
        );

        let mut providers: Vec<Provider> = Vec::new();
        let mut model_name_cache: std::collections::HashMap<[u8; 32], String> =
            std::collections::HashMap::new();

        for addr in &provider_addresses {
            let addr_str = format!("{:?}", addr);
            let info = match contracts.get_provider(&addr_str).await {
                Ok(info) if info.is_active && !info.endpoint.is_empty() => info,
                Ok(_) => continue,
                Err(_) => continue,
            };

            let bid_ids = contracts
                .get_provider_active_bids(*addr)
                .await
                .unwrap_or_default();

            let mut bids: Vec<Bid> = Vec::new();
            for bid_id in &bid_ids {
                let (model_id, price) = match contracts.get_bid_info(*bid_id).await {
                    Ok(Some(info)) => info,
                    _ => continue,
                };

                let model_name = if let Some(cached) = model_name_cache.get(&model_id) {
                    cached.clone()
                } else {
                    let name = contracts
                        .get_model_name(model_id)
                        .await
                        .ok()
                        .flatten()
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| format!("0x{}", hex::encode(&model_id[..8])));
                    model_name_cache.insert(model_id, name.clone());
                    name
                };

                let price_f: f64 = price.to_string().parse().unwrap_or(0.0);
                let price_per_day = if price_f > 0.0 {
                    (price_f * 86400.0) / 1e18
                } else {
                    0.0
                };

                bids.push(Bid {
                    bid_id: format!("0x{}", hex::encode(bid_id)),
                    model_id: format!("0x{}", hex::encode(model_id)),
                    model_name,
                    price_per_second: price.to_string(),
                    price_mor_per_day: price_per_day,
                    price_mor_per_week: price_per_day * 7.0,
                    days_for_10_mor: if price_per_day > 0.0 {
                        format!("{:.1}d", 10.0 / price_per_day)
                    } else {
                        "free".to_string()
                    },
                    duration_for_100_mor: if price_f > 0.0 {
                        format_minutes(price_f, 100.0)
                    } else {
                        "free".to_string()
                    },
                });
            }

            if !bids.is_empty() {
                providers.push(Provider {
                    address: addr_str,
                    endpoint: info.endpoint,
                    bids,
                    signed: false,
                });
            }
        }

        let fetch_time = start.elapsed().as_millis() as u64;
        tracing::info!(
            "Marketplace RPC: {} providers, {} bids in {}ms",
            providers.len(),
            providers.iter().map(|p| p.bids.len()).sum::<usize>(),
            fetch_time
        );

        self.apply_providers(providers, fetch_time, "rpc", 0, 0, 0, String::new())
            .await;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn apply_providers(
        &self,
        providers: Vec<Provider>,
        fetch_time_ms: u64,
        source: &str,
        blocks_behind: u64,
        signed_providers: usize,
        receipt_count: usize,
        merkle_root: String,
    ) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        *self.data.write().await = MarketplaceData {
            provider_count: providers.len(),
            total_bids: providers.iter().map(|p| p.bids.len()).sum(),
            providers,
            loaded_at: now,
            cache_url: self.cache_url.clone(),
            fetch_time_ms,
            source: source.to_string(),
            blocks_behind,
            signed_providers,
            receipt_count,
            merkle_root,
        };
        *self.last_refresh.write().await = Some(Instant::now());
    }
}
