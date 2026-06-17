use crate::error::Result;

use super::build::load_model_names_from_sessions;
use super::types::{ModelDisplay, MorpheusClient};

impl MorpheusClient {
    pub async fn resolve_model_name(&self, model_id: &str) -> String {
        let names = self.model_names.read().await;
        names
            .get(model_id)
            .cloned()
            .unwrap_or_else(|| model_id.to_string())
    }

    pub async fn quarantine_bid(&self, bid_id: &str) {
        let mut q = self.quarantined_bids.write().await;
        q.insert(bid_id.to_lowercase(), std::time::Instant::now());
        tracing::warn!(
            "Quarantined bid {} for 30 minutes",
            &bid_id[..16.min(bid_id.len())]
        );
    }

    pub async fn is_bid_quarantined(&self, bid_id: &str) -> bool {
        let ttl = std::time::Duration::from_secs(1800);
        let q = self.quarantined_bids.read().await;
        if let Some(when) = q.get(&bid_id.to_lowercase()) {
            when.elapsed() < ttl
        } else {
            false
        }
    }

    pub async fn resolve_model_display(&self, model_id: &str) -> ModelDisplay {
        let resolved = self.resolve_model_name(model_id).await;
        let unknown = resolved.starts_with("0x") && resolved.len() > 20;
        if unknown {
            ModelDisplay {
                display_name: "Pending model lookup...".to_string(),
                unknown: true,
                suppress_from_grouping: true,
            }
        } else {
            ModelDisplay {
                display_name: resolved,
                unknown: false,
                suppress_from_grouping: false,
            }
        }
    }

    pub async fn resolve_model_id(&self, model_name: &str) -> String {
        let ids = self.model_ids.read().await;

        if let Some(id) = ids.get(model_name) {
            return id.clone();
        }

        let base_name = model_name
            .strip_suffix(":web")
            .or_else(|| model_name.strip_suffix(":uncensored"))
            .or_else(|| model_name.strip_suffix(":fast"))
            .or_else(|| model_name.strip_suffix(":large"));

        if let Some(base) = base_name {
            if let Some(id) = ids.get(base) {
                tracing::debug!(
                    "Resolved '{}' via base name '{}' -> {}",
                    model_name,
                    base,
                    &id[..12.min(id.len())]
                );
                return id.clone();
            }
        }

        if !model_name.ends_with(":web") {
            let web_name = format!("{}:web", model_name);
            if let Some(id) = ids.get(&web_name) {
                tracing::debug!(
                    "Resolved '{}' via :web variant '{}' -> {}",
                    model_name,
                    web_name,
                    &id[..12.min(id.len())]
                );
                return id.clone();
            }
        }

        tracing::debug!(
            "No model ID mapping for '{}', returning name as-is",
            model_name
        );
        model_name.to_string()
    }

    pub async fn add_model_mapping(&self, model_name: &str, model_id: &str) {
        let mut names = self.model_names.write().await;
        let mut ids = self.model_ids.write().await;

        names.insert(model_id.to_string(), model_name.to_string());
        names.insert(model_name.to_string(), model_id.to_string());
        ids.insert(model_name.to_string(), model_id.to_string());

        tracing::debug!(
            "Added model mapping: '{}' <-> {}",
            model_name,
            &model_id[..12.min(model_id.len())]
        );
    }

    pub async fn available_model_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for id in self.lanes.available_models().await {
            names.push(self.resolve_model_name(&id).await);
        }
        names
    }

    pub async fn refresh_catalog(&self) -> Result<()> {
        let catalog = self.catalog.read().await;
        catalog
            .refresh_stakes(&self.contracts, self.wallet.address())
            .await
    }

    pub async fn refresh_sessions(&self) -> Result<()> {
        self.session_manager
            .refresh(&self.wallet, &self.contracts)
            .await?;

        {
            let bid_model_ids = self.build_bid_model_id_map().await;
            if !bid_model_ids.is_empty() {
                let mut pool = self.session_manager.pool_mut().await;
                pool.rekey_by_marketplace(&bid_model_ids);
            }
        }

        {
            let pool = self.session_manager.pool().await;
            self.lanes.update_from_pool(&pool).await;
            self.refresh_model_mappings(&pool).await;
        }

        Ok(())
    }

    async fn refresh_model_mappings(&self, pool: &crate::session::SessionPool) {
        let new_mappings = load_model_names_from_sessions(&self.contracts, pool).await;

        let mut names = self.model_names.write().await;
        let mut ids = self.model_ids.write().await;

        let mut added = 0;
        for (key, value) in new_mappings {
            if !names.contains_key(&key) {
                names.insert(key.clone(), value.clone());
                added += 1;
            }
            if !key.starts_with("0x") && value.starts_with("0x") {
                ids.entry(key).or_insert(value);
            }
        }

        if added > 0 {
            tracing::debug!("Added {} new model mappings after session refresh", added);
        }
    }

}
