//! Per-layer and enriched accessors for `Catalog` (static / probed / wallet).

use super::{Catalog, PROBED_STALE_MS};
use crate::catalog::schema::{EnrichedModel, ProbedModel, StaticModel, WalletStake};

impl Catalog {
    // =========================================================================
    // Static Layer (Level 1)
    // =========================================================================

    /// Get all static models.
    pub fn static_models(&self) -> Vec<&StaticModel> {
        self.static_models.values().collect()
    }

    /// Get static model by ID.
    pub fn get_static(&self, model_id: &str) -> Option<&StaticModel> {
        self.static_models.get(model_id)
    }

    /// Add or update a static model.
    pub fn set_static(&mut self, model: StaticModel) {
        self.static_models.insert(model.id.clone(), model);
    }

    // =========================================================================
    // Probed Layer (Level 2)
    // =========================================================================

    /// Get probed data for a model.
    pub async fn get_probed(&self, model_id: &str) -> Option<ProbedModel> {
        self.probed_models.read().await.get(model_id).cloned()
    }

    /// Record a successful request for a model.
    pub async fn record_success(&self, model_id: &str, latency_ms: u32) {
        let mut probed = self.probed_models.write().await;
        let entry = probed
            .entry(model_id.to_string())
            .or_insert_with(|| ProbedModel::new(model_id));
        entry.record_success(latency_ms);
    }

    /// Record a failed request for a model.
    pub async fn record_failure(&self, model_id: &str, error: &str) {
        let mut probed = self.probed_models.write().await;
        let entry = probed
            .entry(model_id.to_string())
            .or_insert_with(|| ProbedModel::new(model_id));
        entry.record_failure(error);
    }

    /// Get models that need probing.
    pub async fn models_needing_probe(&self) -> Vec<String> {
        let probed = self.probed_models.read().await;
        self.static_models
            .keys()
            .filter(|id| {
                probed
                    .get(*id)
                    .map(|p| p.needs_probing(PROBED_STALE_MS))
                    .unwrap_or(true)
            })
            .cloned()
            .collect()
    }

    // =========================================================================
    // Wallet Stakes Layer (Level 3)
    // =========================================================================

    /// Get wallet stake for a model.
    pub async fn get_stake(&self, model_id: &str) -> Option<WalletStake> {
        self.wallet_stakes.read().await.get(model_id).cloned()
    }

    // =========================================================================
    // Enriched View (All Levels Combined)
    // =========================================================================

    /// Get enriched model by ID.
    pub async fn get(&self, model_id: &str) -> Option<EnrichedModel> {
        let static_model = self.static_models.get(model_id)?;
        let mut enriched = EnrichedModel::from_static(static_model);

        // Add probed data if available
        if let Some(probed) = self.probed_models.read().await.get(model_id) {
            enriched = enriched.with_probed(probed);
        }

        // Add wallet stake if available
        if let Some(stake) = self.wallet_stakes.read().await.get(model_id) {
            enriched = enriched.with_stake(stake);
        }

        Some(enriched)
    }

    /// Get all enriched models.
    pub async fn all_enriched(&self) -> Vec<EnrichedModel> {
        let probed = self.probed_models.read().await;
        let stakes = self.wallet_stakes.read().await;
        self.static_models
            .values()
            .map(|static_model| {
                let mut enriched = EnrichedModel::from_static(static_model);
                if let Some(p) = probed.get(&static_model.id) {
                    enriched = enriched.with_probed(p);
                }
                if let Some(s) = stakes.get(&static_model.id) {
                    enriched = enriched.with_stake(s);
                }
                enriched
            })
            .collect()
    }

    /// Check if model exists.
    pub fn has_model(&self, model_id: &str) -> bool {
        self.static_models.contains_key(model_id)
    }

    /// Get model IDs.
    pub fn model_ids(&self) -> Vec<String> {
        self.static_models.keys().cloned().collect()
    }
}
