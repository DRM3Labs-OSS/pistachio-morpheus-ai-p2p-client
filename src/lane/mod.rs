mod guard;
mod types;

pub use guard::LaneGuard;
pub use types::{ClaimResult, GlobalStats, LaneStats};

use crate::error::Error;
use crate::session::SessionPool;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::RwLock;

pub struct LaneManager {
    active: RwLock<HashMap<String, AtomicUsize>>,
    max: RwLock<HashMap<String, usize>>,
    global_active: AtomicUsize,
    global_max: AtomicUsize,
}

impl LaneManager {
    pub fn from_session_pool(pool: &SessionPool) -> Self {
        let mut max_map = HashMap::new();
        let mut active_map = HashMap::new();
        let mut total_max = 0;

        for (model_id, count) in pool.stats_by_model() {
            tracing::info!(
                "Lane init: model={} lanes={}",
                &model_id[..model_id.len().min(14)],
                count
            );
            max_map.insert(model_id.clone(), count);
            active_map.insert(model_id, AtomicUsize::new(0));
            total_max += count;
        }

        tracing::info!("Lane manager initialized: {} total lanes", total_max);

        Self {
            active: RwLock::new(active_map),
            max: RwLock::new(max_map),
            global_active: AtomicUsize::new(0),
            global_max: AtomicUsize::new(total_max),
        }
    }

    pub async fn claim(&self, model: &str) -> ClaimResult {
        let global_active = self.global_active.load(Ordering::SeqCst);
        let global_max = self.global_max.load(Ordering::SeqCst);

        if global_active >= global_max {
            tracing::info!(
                "Lane rejected (global): model={} global={}/{}",
                &model[..model.len().min(14)],
                global_active,
                global_max
            );
            return ClaimResult::NoOpenLane {
                error: Error::global_capacity_reached(global_active, global_max),
            };
        }

        let max_map = self.max.read().await;
        let max = max_map.get(model).copied().unwrap_or(0);

        if max == 0 {
            let available = self.available_models_inner(&max_map).await;
            tracing::info!(
                "Lane rejected (no lanes): model={} available_buckets={:?}",
                &model[..model.len().min(14)],
                available
                    .iter()
                    .map(|m| &m[..m.len().min(14)])
                    .collect::<Vec<_>>()
            );
            return ClaimResult::NoOpenLane {
                error: Error::no_open_lane(model, 0, 0, available),
            };
        }

        drop(max_map);

        let mut active_map = self.active.write().await;
        let active_counter = active_map
            .entry(model.to_string())
            .or_insert_with(|| AtomicUsize::new(0));

        loop {
            let active = active_counter.load(Ordering::SeqCst);
            if active >= max {
                tracing::info!(
                    "Lane rejected (model full): model={} active={}/{}",
                    &model[..model.len().min(14)],
                    active,
                    max
                );
                let available = self.available_models().await;
                return ClaimResult::NoOpenLane {
                    error: Error::no_open_lane(model, active, max, available),
                };
            }

            match active_counter.compare_exchange(
                active,
                active + 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => {
                    self.global_active.fetch_add(1, Ordering::SeqCst);
                    tracing::info!(
                        "Lane claimed: model={} active={}/{}",
                        &model[..model.len().min(14)],
                        active + 1,
                        max
                    );
                    return ClaimResult::Claimed {
                        session_id: format!("session_{}", active + 1),
                        stats: LaneStats {
                            active: active + 1,
                            max,
                        },
                    };
                }
                Err(_) => continue,
            }
        }
    }

    pub async fn release(&self, model: &str) {
        let active_map = self.active.read().await;
        if let Some(counter) = active_map.get(model) {
            let prev = counter.fetch_sub(1, Ordering::SeqCst);
            if prev > 0 {
                self.global_active.fetch_sub(1, Ordering::SeqCst);
                let max_map = self.max.read().await;
                let max = max_map.get(model).copied().unwrap_or(0);
                tracing::info!(
                    "Lane released: model={} active={}/{}",
                    &model[..model.len().min(14)],
                    prev - 1,
                    max
                );
            }
        }
    }

    pub async fn stats(&self, model: &str) -> LaneStats {
        let max_map = self.max.read().await;
        let max = max_map.get(model).copied().unwrap_or(0);

        let active_map = self.active.read().await;
        let active = active_map
            .get(model)
            .map(|c| c.load(Ordering::SeqCst))
            .unwrap_or(0);

        LaneStats { active, max }
    }

    pub async fn global_stats(&self) -> GlobalStats {
        let active = self.global_active.load(Ordering::SeqCst);
        let max = self.global_max.load(Ordering::SeqCst);

        let max_map = self.max.read().await;
        let active_map = self.active.read().await;

        let by_model: HashMap<String, LaneStats> = max_map
            .iter()
            .map(|(model, &max)| {
                let active = active_map
                    .get(model)
                    .map(|c| c.load(Ordering::SeqCst))
                    .unwrap_or(0);
                (model.clone(), LaneStats { active, max })
            })
            .collect();

        GlobalStats {
            active,
            max,
            by_model,
        }
    }

    pub async fn available_models(&self) -> Vec<String> {
        let max_map = self.max.read().await;
        self.available_models_inner(&max_map).await
    }

    async fn available_models_inner(&self, max_map: &HashMap<String, usize>) -> Vec<String> {
        let active_map = self.active.read().await;

        max_map
            .iter()
            .filter(|(model, &max)| {
                let active = active_map
                    .get(*model)
                    .map(|c| c.load(Ordering::SeqCst))
                    .unwrap_or(0);
                active < max
            })
            .map(|(model, _)| model.clone())
            .collect()
    }

    pub async fn update_from_pool(&self, pool: &SessionPool) {
        let stats = pool.stats_by_model();
        let mut max_map = self.max.write().await;

        max_map.clear();
        let mut total = 0;

        for (model_id, count) in stats {
            max_map.insert(model_id, count);
            total += count;
        }

        self.global_max.store(total, Ordering::SeqCst);
        tracing::info!("Lane manager updated: {} total lanes", total);
    }
}
