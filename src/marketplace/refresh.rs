use crate::error::Result;
use std::time::Duration;
use tracing::{info, warn};

use super::cache::{MarketplaceCache, AUTO_REFRESH_INTERVAL};
use super::types::{CacheStatus, MarketplaceData};

impl MarketplaceCache {
    pub async fn get(&self) -> MarketplaceData {
        self.data.read().await.clone()
    }

    pub async fn status(&self) -> CacheStatus {
        let data = self.data.read().await;
        let last_error = self.last_error.read().await;

        CacheStatus {
            url: self.cache_url.clone(),
            connected: last_error.is_none() && data.loaded_at > 0,
            last_fetch_ms: data.fetch_time_ms,
            cache_age_secs: self.cache_age_secs().await,
            provider_count: data.provider_count,
            total_bids: data.total_bids,
            error: last_error.clone(),
            source: data.source.clone(),
            blocks_behind: data.blocks_behind,
        }
    }

    pub fn cache_url(&self) -> &str {
        &self.cache_url
    }

    pub async fn needs_refresh(&self) -> bool {
        match *self.last_refresh.read().await {
            Some(last) => last.elapsed() > AUTO_REFRESH_INTERVAL,
            None => true,
        }
    }

    pub async fn cache_age_secs(&self) -> u64 {
        match *self.last_refresh.read().await {
            Some(last) => last.elapsed().as_secs(),
            None => u64::MAX,
        }
    }

    pub async fn ensure_loaded(&self) -> Result<()> {
        {
            let data = self.data.read().await;
            if data.provider_count > 0 {
                return Ok(());
            }
        }
        self.load().await
    }

    pub fn spawn_refresh(self: &std::sync::Arc<Self>) {
        let cache = std::sync::Arc::clone(self);
        tokio::spawn(async move {
            if let Err(e) = cache.load().await {
                warn!("Failed to refresh marketplace cache: {}", e);
            }
        });
    }

    pub fn start_background_refresh(self: &std::sync::Arc<Self>, interval: Duration) {
        let cache = std::sync::Arc::clone(self);
        tokio::spawn(async move {
            let mut interval_timer = tokio::time::interval(interval);
            interval_timer.tick().await;

            loop {
                interval_timer.tick().await;
                info!("Background marketplace refresh starting...");
                if let Err(e) = cache.load().await {
                    warn!("Background marketplace refresh failed: {}", e);
                }
            }
        });
    }
}
