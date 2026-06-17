use super::manager::SessionManager;
use super::pool::SessionPool;
use crate::catalog::Catalog;
use crate::contracts::ContractClient;
use crate::marketplace::MarketplaceCache;
use crate::wallet::Wallet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use super::manager::{BackgroundRefreshHandle, ReclaimMode};
use super::refresh_actions::{
    collect_preventive_renewals, interruptible_sleep, run_auto_reclaim_pass,
};

impl SessionManager {
    #[allow(clippy::too_many_arguments)]
    pub fn start_background_refresh(
        &self,
        wallet: Arc<Wallet>,
        contracts: Arc<ContractClient>,
        _cache_url: String,
        refresh_interval: Duration,
        auto_renew_threshold: Duration,
        marketplace: Option<Arc<MarketplaceCache>>,
        catalog: Option<Arc<tokio::sync::RwLock<Catalog>>>,
        lanes: Option<Arc<crate::lane::LaneManager>>,
        chain_write_lock: Option<Arc<tokio::sync::Mutex<()>>>,
    ) -> BackgroundRefreshHandle {
        let receipt_store = Arc::clone(&self.receipt_store);
        let pool = Arc::clone(&self.pool);
        let refresh_running = Arc::clone(&self.refresh_running);
        let next_refresh = Arc::clone(&self.next_refresh);
        let last_refresh = Arc::clone(&self.last_refresh);
        let refresh_count = Arc::clone(&self.refresh_count);
        let restake_enabled = Arc::clone(&self.restake_enabled);
        let reclaim_mode = Arc::clone(&self.reclaim_mode);
        let refresh_paused = Arc::clone(&self.refresh_paused);
        let auto_reclaim_enabled = Arc::clone(&self.auto_reclaim_enabled);

        refresh_running.store(true, Ordering::SeqCst);

        let handle = tokio::spawn(async move {
            tracing::info!(
                "Starting background session refresh (interval: {:?}, auto-restake: {})",
                refresh_interval,
                marketplace.is_some()
            );

            let mut consecutive_failures: u32 = 0;

            while refresh_running.load(Ordering::SeqCst) {
                let sleep_duration = {
                    let pool_read = pool.read().await;
                    calculate_next_refresh_delay(&pool_read, refresh_interval, auto_renew_threshold)
                };

                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                next_refresh.store(now + sleep_duration.as_secs(), Ordering::SeqCst);

                tracing::debug!("Next session refresh in {:?}", sleep_duration);

                interruptible_sleep(sleep_duration, &refresh_running).await;

                if !refresh_running.load(Ordering::SeqCst) {
                    break;
                }

                tracing::info!("Background session refresh: starting chain load");
                let refresh_result = tokio::time::timeout(
                    Duration::from_secs(60),
                    SessionPool::load_from_contracts(&wallet, &contracts),
                )
                .await;
                let refresh_result = match refresh_result {
                    Ok(inner) => inner,
                    Err(_) => {
                        tracing::error!("Session refresh timed out after 30s");
                        Err(crate::error::Error::sdk(
                            "refresh_timeout",
                            "Session refresh timed out after 30s",
                        ))
                    }
                };
                match refresh_result {
                    Ok(new_pool) => {
                        if refresh_paused.load(Ordering::SeqCst) {
                            tracing::info!(
                                "Background refresh: skipping merge (reclaim in progress)"
                            );
                            continue;
                        }
                        tracing::info!("Background refresh: acquiring pool write lock");
                        let (old_total, new_total) = {
                            let mut pool_write = pool.write().await;
                            tracing::info!("Background refresh: pool write lock acquired, merging");
                            let old_total = pool_write.total();
                            pool_write.merge_from(new_pool);
                            let new_total = pool_write.total();
                            if let Some(ref l) = lanes {
                                l.update_from_pool(&pool_write).await;
                            }
                            (old_total, new_total)
                        };
                        if let Some(ref cat) = catalog {
                            let pool_read = pool.read().await;
                            let cat_write = cat.write().await;
                            cat_write.refresh_stakes_from_pool(&pool_read).await;
                        }

                        let auto_reclaim_on = auto_reclaim_enabled.load(Ordering::SeqCst);
                        if reclaim_mode.load(Ordering::SeqCst) == ReclaimMode::Auto as u8
                            && auto_reclaim_on
                        {
                            run_auto_reclaim_pass(&wallet, &pool, &catalog, &chain_write_lock)
                                .await;
                        }

                        let sessions_to_renew =
                            collect_preventive_renewals(&pool, auto_renew_threshold).await;

                        if !sessions_to_renew.is_empty() {
                            if !restake_enabled.load(Ordering::SeqCst) {
                                tracing::warn!(
                                    "Preventive restake: {} sessions expiring but restake is DISABLED (plan stopped). \
                                     Not opening new sessions. Enable via POST /admin/api/plan/start.",
                                    sessions_to_renew.len()
                                );
                            } else if let Some(ref mp) = marketplace {
                                crate::operations::stake::run_auto_restake(
                                    &wallet,
                                    mp,
                                    &sessions_to_renew,
                                    receipt_store.get(),
                                    chain_write_lock.as_ref(),
                                )
                                .await;
                            }
                        }

                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs();
                        last_refresh.store(now, Ordering::SeqCst);
                        refresh_count.fetch_add(1, Ordering::SeqCst);

                        if old_total != new_total {
                            tracing::info!(
                                "Session refresh complete: {} -> {} sessions",
                                old_total,
                                new_total
                            );
                        } else {
                            tracing::debug!("Session refresh complete: {} sessions", new_total);
                        }

                        consecutive_failures = 0;
                    }
                    Err(e) => {
                        let err_msg = e.to_string();
                        let is_auth_error = err_msg.contains("attestation required")
                            || err_msg.contains("version is too old")
                            || err_msg.contains("Pass NFT required")
                            || err_msg.contains("chain auth failed");

                        if is_auth_error {
                            tracing::error!(
                                "Session refresh blocked by auth error (not retrying): {}",
                                err_msg
                            );
                            interruptible_sleep(Duration::from_secs(300), &refresh_running).await;
                            continue;
                        }

                        consecutive_failures += 1;
                        let backoff = refresh_interval
                            .mul_f64(2u64.pow(consecutive_failures.min(8)) as f64)
                            .min(Duration::from_secs(300));
                        tracing::warn!(
                            "Failed to refresh sessions (attempt {}, next retry in {:?}): {}",
                            consecutive_failures,
                            backoff,
                            e
                        );
                        interruptible_sleep(backoff, &refresh_running).await;
                        continue;
                    }
                }
            }

            tracing::info!("Background session refresh stopped");
        });

        BackgroundRefreshHandle {
            refresh_running: Arc::clone(&self.refresh_running),
            _handle: handle,
        }
    }
}

fn calculate_next_refresh_delay(
    pool: &SessionPool,
    refresh_interval: Duration,
    auto_renew_threshold: Duration,
) -> Duration {
    let earliest_renewal = pool
        .sessions
        .values()
        .flat_map(|v| v.iter())
        .filter(|s| !s.is_expired())
        .map(|s| s.seconds_until_expiry())
        .filter(|&secs| secs > 0)
        .min()
        .map(|secs| {
            let secs_until_threshold = secs - auto_renew_threshold.as_secs() as i64;
            if secs_until_threshold > 0 {
                Duration::from_secs(secs_until_threshold as u64)
            } else {
                Duration::from_secs(60)
            }
        });

    match earliest_renewal {
        Some(renewal_time) => refresh_interval.min(renewal_time),
        None => refresh_interval,
    }
}
