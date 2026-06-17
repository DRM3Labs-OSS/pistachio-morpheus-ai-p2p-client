//! Per-pass side-effect actions for the background refresh loop:
//! auto-reclaim of expired sessions and preventive restake of soon-to-expire
//! sessions. Split out of `refresh.rs` to keep the loop body readable.

use super::pool::SessionPool;
use crate::catalog::Catalog;
use crate::wallet::Wallet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

/// Closes expired sessions on-chain (one signing client, sequential closes with
/// a 2s gap) then prunes them from the pool and refreshes catalog stakes.
pub(super) async fn run_auto_reclaim_pass(
    wallet: &Arc<Wallet>,
    pool: &Arc<RwLock<SessionPool>>,
    catalog: &Option<Arc<RwLock<Catalog>>>,
    chain_write_lock: &Option<Arc<tokio::sync::Mutex<()>>>,
) {
    let wallet_addr = wallet.address();
    let expired_ids: Vec<String> = {
        let pool_expired = {
            let pool_read = pool.read().await;
            pool_read.expired_session_ids()
        };
        if !pool_expired.is_empty() {
            pool_expired
        } else if let Some(wd) = crate::wallet::fetch_wallet_full("", wallet_addr).await {
            wd.claimable_session_list
                .iter()
                .map(|s| s.id.clone())
                .collect()
        } else {
            Vec::new()
        }
    };

    if expired_ids.is_empty() {
        return;
    }

    tracing::info!(
        "Auto-reclaim: {} expired session(s) to close",
        expired_ids.len()
    );

    let config = crate::config::Config::from_env().ok();
    let signing_client = if let Some(ref cfg) = config {
        if let Some(ref pk) = cfg.private_key {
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
        }
    } else {
        None
    };

    if let Some(sc) = signing_client {
        for session_id_hex in &expired_ids {
            if let Ok(sid) = crate::hex_to_bytes32(session_id_hex) {
                let close_result = if let Some(ref lock) = chain_write_lock {
                    let _guard = lock.lock().await;
                    sc.close_expired_session(sid, None).await
                } else {
                    sc.close_expired_session(sid, None).await
                };
                match close_result {
                    Ok(result) => {
                        tracing::info!(
                            "Auto-reclaimed {}: MOR returned ({})",
                            &session_id_hex[..12.min(session_id_hex.len())],
                            result
                        );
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
        }
    }

    {
        let mut pool_write = pool.write().await;
        for sid in &expired_ids {
            pool_write.remove_session(sid);
        }
    }
    if let Some(ref cat) = catalog {
        let pool_read = pool.read().await;
        let cat_write = cat.write().await;
        cat_write.refresh_stakes_from_pool(&pool_read).await;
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
