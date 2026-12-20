use super::schema::{EnrichedModel, HealthStatus};
use super::{Catalog, CatalogSummary, ModelInfo};
use crate::catalog::filter::{FilterPreview, ModelFilter, SelectionStrategy};
use rand::seq::SliceRandom;

impl Catalog {
    pub async fn filter(&self, filter: &ModelFilter) -> Vec<EnrichedModel> {
        self.all_enriched()
            .await
            .into_iter()
            .filter(|m| filter.matches(m))
            .collect()
    }

    pub async fn preview(&self, filter: &ModelFilter) -> FilterPreview {
        let matches = self.filter(filter).await;
        let model_ids: Vec<String> = matches.iter().map(|m| m.id.clone()).collect();
        let has_capacity = matches.iter().any(|m| m.has_capacity());
        let total_lanes_available: u32 =
            matches.iter().map(|m| m.lanes_available.unwrap_or(0)).sum();

        FilterPreview {
            count: matches.len(),
            model_ids,
            has_capacity,
            total_lanes_available,
            filter: filter.clone(),
        }
    }

    pub async fn select(
        &self,
        filter: &ModelFilter,
        strategy: SelectionStrategy,
    ) -> Option<EnrichedModel> {
        let mut matches = self.filter(filter).await;

        if matches.is_empty() {
            return None;
        }

        match strategy {
            SelectionStrategy::First => Some(matches.remove(0)),
            SelectionStrategy::Random => {
                let mut rng = rand::thread_rng();
                matches.choose(&mut rng).cloned()
            }
            SelectionStrategy::Fastest => {
                matches.sort_by_key(|m| m.avg_latency_ms.unwrap_or(u32::MAX));
                Some(matches.remove(0))
            }
            SelectionStrategy::MostCapacity => {
                matches.sort_by_key(|m| std::cmp::Reverse(m.lanes_available.unwrap_or(0)));
                Some(matches.remove(0))
            }
            SelectionStrategy::HealthFirst => {
                matches.sort_by(|a, b| {
                    let health_a = a.health.as_ref().unwrap_or(&HealthStatus::Unknown);
                    let health_b = b.health.as_ref().unwrap_or(&HealthStatus::Unknown);
                    let order_a = match health_a {
                        HealthStatus::Healthy => 0,
                        HealthStatus::Unknown => 1,
                        HealthStatus::Degraded => 2,
                        HealthStatus::Broken => 3,
                    };
                    let order_b = match health_b {
                        HealthStatus::Healthy => 0,
                        HealthStatus::Unknown => 1,
                        HealthStatus::Degraded => 2,
                        HealthStatus::Broken => 3,
                    };
                    order_a.cmp(&order_b)
                });
                Some(matches.remove(0))
            }
            SelectionStrategy::RoundRobin => {
                let mut counter = self.round_robin_counter.write().await;
                let idx = *counter % matches.len();
                *counter += 1;
                Some(matches.remove(idx))
            }
        }
    }

    pub fn is_stale(&self) -> bool {
        self.last_static_load.elapsed() > super::STALE_THRESHOLD
    }

    pub fn age(&self) -> std::time::Duration {
        self.last_static_load.elapsed()
    }

    pub async fn summary(&self) -> CatalogSummary {
        let probed = self.probed_models.read().await;
        let stakes = self.wallet_stakes.read().await;

        let total_sessions: u32 = stakes.values().map(|s| s.sessions).sum();
        let total_lanes: u32 = stakes.values().map(|s| s.lanes).sum();
        let active_lanes: u32 = stakes.values().map(|s| s.lanes_active).sum();

        CatalogSummary {
            total_models: self.static_models.len(),
            probed_models: probed.len(),
            staked_models: stakes.len(),
            total_sessions,
            total_lanes,
            active_lanes,
            static_stale: self.is_stale(),
            static_age_secs: self.age().as_secs(),
            models: self.all_enriched().await,
        }
    }

    pub async fn all(&self) -> Vec<ModelInfo> {
        self.all_enriched()
            .await
            .iter()
            .map(ModelInfo::from)
            .collect()
    }
}
