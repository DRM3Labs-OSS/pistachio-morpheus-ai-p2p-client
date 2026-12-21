//! Per-pass side-effect actions for the background refresh loop:
//! auto-reclaim of expired sessions and preventive restake of soon-to-expire
//! sessions. Split out of `refresh.rs` to keep the loop body readable.

use super::pool::SessionPool;
use crate::catalog::Catalog;
use crate::contracts::ContractClient;
use crate::marketplace::MarketplaceCache;
use crate::wallet::Wallet;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

/// Background Auto-Reclaim & Auto-Withdraw pass:
///
/// 1. Closes expired sessions on-chain (sequentially with a 2s gap), ALWAYS
///    fetching the provider-signed `session.report` first so closes settle as
///    clean non-dispute closes (`closeoutType=0`). On Base mainnet's Morpheus
///    Diamond, closed collateral enters the ~24h `getUserStakesOnHold` (`hold_`)
///    bucket before unlocking.
/// 2. Automatically checks `getUserStakesOnHold()` and sweeps any unlocked
///    (`available_ > 0`) MOR back to the liquid wallet via `withdrawUserStakes`
///    — even when Auto-Staker is OFF — so the full lifecycle
///    (open → expire → clean close → ~24h hold → withdraw) is hands-free.
pub(super) async fn run_auto_reclaim_pass(
    wallet: &Arc<Wallet>,
    contracts: &Arc<ContractClient>,
    marketplace: &Option<Arc<MarketplaceCache>>,
    pool: &Arc<RwLock<SessionPool>>,
    catalog: &Option<Arc<RwLock<Catalog>>>,
    chain_write_lock: &Option<Arc<tokio::sync::Mutex<()>>>,
) {
    let wallet_addr = wallet.address();
    // Collect (session_id, optional provider_addr, expired_hours_ago)
    let expired_candidates: Vec<(String, Option<String>, u64)> = {
        let pool_expired: Vec<(String, Option<String>, u64)> = {
            let pool_read = pool.read().await;
            pool_read
                .expired
                .iter()
                .map(|e| {
                    let prov = if e.provider.is_empty() {
                        None
                    } else {
                        Some(e.provider.to_lowercase())
                    };
                    (e.id.clone(), prov, e.expired_hours_ago)
                })
                .collect()
        };
        if !pool_expired.is_empty() {
            pool_expired
        } else if let Some(wd) = crate::wallet::fetch_wallet_full("", wallet_addr).await {
            wd.claimable_session_list
                .iter()
                .map(|s| {
                    let prov = if s.provider.is_empty() {
                        None
                    } else {
                        Some(s.provider.to_lowercase())
                    };
                    (s.id.clone(), prov, 0)
                })
                .collect()
        } else {
            Vec::new()
        }
    };

    // Check if any previously closed stakes have finished their ~24h hold and
    // are ready to sweep back into the liquid wallet via withdrawUserStakes.
    let withdrawable_on_hold = contracts
        .get_user_stakes_on_hold_for(wallet_addr)
        .await
        .map(|(avail, _hold)| !avail.is_zero())
        .unwrap_or(false);

    if expired_candidates.is_empty() && !withdrawable_on_hold {
        return;
    }

    let config = crate::config::Config::from_env().ok();
    let private_key = config.as_ref().and_then(|c| c.private_key.clone());
    let signing_client = if let (Some(ref cfg), Some(ref pk)) = (&config, &private_key) {
        crate::contracts::SigningContractClient::new(
            &crate::rpc::next_write_rpc(),
            pk,
            &cfg.diamond_address,
            &cfg.mor_token_address,
        )
        .await
        .ok()
    } else {
        None
    };

    let Some(sc) = signing_client else {
        return;
    };

    // Step 1: Smoothly auto-withdraw any unlocked MOR from the ~24h hold bucket.
    if withdrawable_on_hold {
        tracing::info!(
            "Auto-withdraw: unlocked MOR detected on hold — submitting withdrawUserStakes"
        );
        let wd_result = if let Some(ref lock) = chain_write_lock {
            let _guard = lock.lock().await;
            sc.withdraw_user_stakes().await
        } else {
            sc.withdraw_user_stakes().await
        };
        match wd_result {
            Ok(tx) => tracing::info!("Auto-withdraw: unlocked MOR returned to wallet ({})", tx),
            Err(e) => tracing::warn!("Auto-withdraw failed (will retry next pass): {}", e),
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    if expired_candidates.is_empty() {
        return;
    }

    tracing::info!(
        "Auto-reclaim: {} expired session(s) to close cleanly",
        expired_candidates.len()
    );

    // Build provider_addr -> endpoint map from MarketplaceCache for non-dispute session.report
    let endpoint_map: HashMap<String, String> = if let Some(ref mp) = marketplace {
        mp.get()
            .await
            .providers
            .into_iter()
            .filter(|p| !p.endpoint.is_empty())
            .map(|p| (p.address.to_lowercase(), p.endpoint))
            .collect()
    } else {
        HashMap::new()
    };

    let provider_client = match private_key.as_deref() {
        Some(pk) => crate::provider::ProviderClient::new(pk, "").await.ok(),
        None => None,
    };

    let mut closed_ids: Vec<String> = Vec::new();

    for (session_id_hex, known_provider, expired_hours_ago) in &expired_candidates {
        let Ok(sid) = crate::hex_to_bytes32(session_id_hex) else {
            continue;
        };

        // Resolve provider address (from pool or on-chain get_session_raw)
        let provider_addr = match known_provider {
            Some(p) => Some(p.clone()),
            None => contracts
                .get_session_raw(sid)
                .await
                .ok()
                .map(|info| info.provider.to_string().to_lowercase()),
        };

        // Request provider-signed report for clean non-dispute settlement
        let mut provider_report: Option<(Vec<u8>, Vec<u8>)> = None;
        if let (Some(ref pc), Some(ref paddr)) = (&provider_client, &provider_addr) {
            if let Some(ep) = endpoint_map.get(paddr) {
                let url = if ep.starts_with("http") {
                    ep.clone()
                } else {
                    format!("http://{}", ep)
                };
                match tokio::time::timeout(
                    Duration::from_secs(12),
                    pc.request_provider_report(&url, session_id_hex),
                )
                .await
                {
                    Ok(Ok(report)) => {
                        tracing::info!(
                            "Auto-reclaim: obtained provider-signed report for {} from {} (clean non-dispute close; enters ~24h hold before auto-withdraw)",
                            &session_id_hex[..12.min(session_id_hex.len())],
                            ep
                        );
                        provider_report = Some(report);
                    }
                    Ok(Err(e)) => {
                        tracing::warn!(
                            "Auto-reclaim: session.report failed for {} from {}: {}",
                            &session_id_hex[..12.min(session_id_hex.len())],
                            ep,
                            e
                        );
                    }
                    Err(_) => {
                        tracing::warn!(
                            "Auto-reclaim: session.report timed out for {} from {}",
                            &session_id_hex[..12.min(session_id_hex.len())],
                            ep
                        );
                    }
                }
            } else {
                tracing::warn!(
                    "Auto-reclaim: no marketplace endpoint found for provider {} (session {})",
                    paddr,
                    &session_id_hex[..12.min(session_id_hex.len())]
                );
            }
        }

        // Defer freshly-expired (<1h) sessions when a provider briefly misses
        // session.report so we avoid unnecessary dispute closes; retry next pass.
        if should_defer_dispute_close(provider_report.is_some(), *expired_hours_ago) {
            tracing::warn!(
                "Auto-reclaim: deferring close for {} (no provider report yet, expired <1h) to avoid dispute close; will retry on next pass",
                &session_id_hex[..12.min(session_id_hex.len())]
            );
            continue;
        }

        let has_provider_report = provider_report.is_some();
        let close_result = if let Some(ref lock) = chain_write_lock {
            let _guard = lock.lock().await;
            sc.close_expired_session(sid, provider_report).await
        } else {
            sc.close_expired_session(sid, provider_report).await
        };
        match close_result {
            Ok(result) => {
                if let Some(ref paddr) = provider_addr {
                    crate::provider_reputation::record_close_report(paddr, has_provider_report);
                }
                tracing::info!(
                    "Auto-reclaimed {}: settled on-chain ({}); MOR enters ~24h hold then auto-withdraws",
                    &session_id_hex[..12.min(session_id_hex.len())],
                    result
                );
                closed_ids.push(session_id_hex.clone());
            }
            Err(e) => {
                tracing::warn!(
                    "Auto-reclaim failed for {}: {}",
                    &session_id_hex[..12.min(session_id_hex.len())],
                    e
                );
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }

    if !closed_ids.is_empty() {
        {
            let mut pool_write = pool.write().await;
            for sid in &closed_ids {
                pool_write.remove_session(sid);
            }
        }
        if let Some(ref cat) = catalog {
            let pool_read = pool.read().await;
            let cat_write = cat.write().await;
            cat_write.refresh_stakes_from_pool(&pool_read).await;
        }
    }
}

/// Scans the pool for sessions inside the renew threshold whose model has no
/// fresh replacement and returns `model_id -> stake_mor` for restaking.
pub(super) async fn collect_preventive_renewals(
    pool: &Arc<RwLock<SessionPool>>,
    auto_renew_threshold: Duration,
) -> std::collections::HashMap<String, f64> {
    let pool_read = pool.read().await;
    let threshold_secs = auto_renew_threshold.as_secs() as i64;
    let mut sessions_to_renew: std::collections::HashMap<String, f64> =
        std::collections::HashMap::new();
    for sessions in pool_read.sessions.values() {
        for session in sessions {
            let secs_left = session.seconds_until_expiry();
            if secs_left > 0 && secs_left <= threshold_secs {
                let stake_mor = session.stake_amount.parse::<u128>().unwrap_or(0) as f64 / 1e18;
                if stake_mor >= 2.0 {
                    let model_session_count = sessions
                        .iter()
                        .filter(|s| s.seconds_until_expiry() > threshold_secs)
                        .count();
                    if model_session_count == 0 {
                        tracing::info!(
                            "Preventive restake: session on '{}' expires in {}m — opening replacement",
                            &session.model_id[..18.min(session.model_id.len())],
                            secs_left / 60
                        );
                        sessions_to_renew
                            .entry(session.model_id.clone())
                            .or_insert(stake_mor);
                    }
                }
            }
        }
    }
    sessions_to_renew
}

/// Sleeps `total` in 10s chunks, bailing early when refresh is stopped.
pub(super) async fn interruptible_sleep(total: Duration, refresh_running: &Arc<AtomicBool>) {
    let mut remaining = total;
    while remaining > Duration::ZERO && refresh_running.load(Ordering::SeqCst) {
        let sleep_chunk = remaining.min(Duration::from_secs(10));
        tokio::time::sleep(sleep_chunk).await;
        remaining = remaining.saturating_sub(sleep_chunk);
    }
}

/// Returns `true` when Auto-Reclaim should defer closing an expired session to
/// avoid triggering the Morpheus 24-hour dispute hold (`hold_`) due to a
/// transient `session.report` failure on a freshly-expired session.
pub(super) fn should_defer_dispute_close(
    has_provider_report: bool,
    expired_hours_ago: u64,
) -> bool {
    !has_provider_report && expired_hours_ago < 1
}

#[cfg(test)]
mod tests {
    use super::should_defer_dispute_close;

    #[test]
    fn never_defers_when_provider_report_is_present() {
        assert!(!should_defer_dispute_close(true, 0));
        assert!(!should_defer_dispute_close(true, 5));
    }

    #[test]
    fn defers_fresh_expiry_without_provider_report_to_avoid_24h_lock() {
        assert!(should_defer_dispute_close(false, 0));
    }

    #[test]
    fn falls_back_to_dispute_close_after_one_hour_if_provider_stays_down() {
        assert!(!should_defer_dispute_close(false, 1));
        assert!(!should_defer_dispute_close(false, 12));
    }
}
