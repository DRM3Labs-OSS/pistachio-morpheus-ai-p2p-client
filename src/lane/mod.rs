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
                // Drop the write guard on `self.active` before calling
                // `available_models()`, which acquires a read lock on `self.active`.
                // Holding the write guard across that call self-deadlocks the task
                // and freezes every subsequent lane claim/release.
                drop(active_map);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Session, SessionSource};
    use std::sync::Arc;
    use std::time::Duration;

    fn make_session(id: &str, model_id: &str) -> Session {
        Session {
            id: id.to_string(),
            provider: "0x1111111111111111111111111111111111111111".to_string(),
            model_id: model_id.to_string(),
            bid_id: "0x2222".to_string(),
            opened_at: 0,
            expires_at: u64::MAX,
            stake_amount: "1000000000000000000".to_string(),
            price_per_second: "1".to_string(),
            provider_endpoint: "127.0.0.1:3333".to_string(),
            in_use: false,
            source: SessionSource::Cached,
        }
    }

    #[tokio::test]
    async fn claim_when_model_full_does_not_deadlock() {
        let mut pool = SessionPool::new();
        pool.add_session(make_session("s1", "model-a"));
        pool.add_session(make_session("s2", "model-a"));
        pool.add_session(make_session("s3", "model-b"));
        let lanes = Arc::new(LaneManager::from_session_pool(&pool));

        assert!(matches!(
            lanes.claim("model-a").await,
            ClaimResult::Claimed { .. }
        ));
        assert!(matches!(
            lanes.claim("model-a").await,
            ClaimResult::Claimed { .. }
        ));

        // Third claim on model-a hits active >= max while global_active (2) < global_max (3).
        // Previously this self-deadlocked on self.active RwLock.
        let third = tokio::time::timeout(Duration::from_secs(1), lanes.claim("model-a"))
            .await
            .expect("LaneManager::claim deadlocked when model was full");
        assert!(matches!(third, ClaimResult::NoOpenLane { .. }));

        // Releasing must also complete immediately without blocking.
        tokio::time::timeout(Duration::from_secs(1), lanes.release("model-a"))
            .await
            .expect("LaneManager::release blocked after full-model rejection");
        assert_eq!(lanes.stats("model-a").await.active, 1);
    }

    #[tokio::test]
    async fn lane_guard_releases_on_drop_and_explicit_release_is_idempotent() {
        let mut pool = SessionPool::new();
        pool.add_session(make_session("s1", "model-a"));
        let lanes = Arc::new(LaneManager::from_session_pool(&pool));

        assert!(matches!(
            lanes.claim("model-a").await,
            ClaimResult::Claimed { .. }
        ));
        {
            let _guard = LaneGuard::new(&lanes, "model-a".to_string());
        }
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!(lanes.stats("model-a").await.active, 0);

        assert!(matches!(
            lanes.claim("model-a").await,
            ClaimResult::Claimed { .. }
        ));
        {
            let mut guard = LaneGuard::new(&lanes, "model-a".to_string());
            guard.release().await;
            // Dropping after explicit release must not underflow/double-release.
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!(lanes.stats("model-a").await.active, 0);
    }
}
