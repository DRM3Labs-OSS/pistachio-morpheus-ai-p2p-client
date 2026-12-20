//! Chain-load path for `SessionPool` — pulls the wallet's sessions directly
//! from contracts (paginated + concurrent) and sorts them into active /
//! expired / closed buckets. Split out of `pool.rs` to keep that file focused
//! on the in-memory pool accessors.

use super::pool::SessionPool;
use super::types::{ExpiredSession, Session, SessionLoadStats, SessionSource};
use crate::contracts::ContractClient;
use crate::error::Result;
use crate::wallet::Wallet;

impl SessionPool {
    pub async fn load_from_contracts(wallet: &Wallet, contracts: &ContractClient) -> Result<Self> {
        tracing::info!("Loading sessions from contracts for {}", wallet.address());

        let mut pool = Self::new();

        let mut session_ids: Vec<[u8; 32]> = Vec::new();
        let mut offset: u64 = 0;
        const PAGE_SIZE: u64 = 500;
        loop {
            match contracts
                .get_user_sessions(wallet.address(), offset, PAGE_SIZE)
                .await
            {
                Ok(ids) => {
                    let count = ids.len() as u64;
                    session_ids.extend(ids);
                    if count < PAGE_SIZE {
                        break;
                    }
                    offset += PAGE_SIZE;
                }
                Err(e) => {
                    let msg = e.to_string();
                    let is_transient_rpc = msg.contains("429")
                        || msg.contains("HTTP error")
                        || msg.contains("rate limit")
                        || msg.contains("timed out")
                        || msg.contains("connection");
                    if is_transient_rpc {
                        tracing::warn!(
                            "Transient RPC error listing sessions at offset {} — aborting refresh to preserve active pool: {}",
                            offset,
                            e
                        );
                        return Err(e);
                    }
                    if session_ids.is_empty() {
                        tracing::warn!(
                            "Could not load sessions from contract (this is OK if you have no stakes): {}",
                            e
                        );
                        return Ok(pool);
                    }
                    tracing::warn!("Session pagination stopped at offset {}: {}", offset, e);
                    break;
                }
            }
        }

        if session_ids.is_empty() {
            tracing::info!("No existing sessions found for wallet");
            return Ok(pool);
        }

        let known_closed = crate::wallet::chain_cache::ChainSessionCache::load_closed_set();
        let total_before = session_ids.len();
        if !known_closed.is_empty() {
            session_ids.retain(|id| !known_closed.contains(id));
        }
        let skipped = total_before - session_ids.len();

        tracing::info!(
            "Found {} session IDs ({} skipped as known-closed, {} to check)",
            total_before,
            skipped,
            session_ids.len()
        );

        let mut stats = SessionLoadStats::default();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        use futures::stream::{self, StreamExt};

        const BATCH_SIZE: usize = crate::contracts::diamond::MULTICALL_SESSION_BATCH_SIZE;
        const BATCH_CONCURRENCY: usize = 4;

        let chunks: Vec<Vec<[u8; 32]>> =
            session_ids.chunks(BATCH_SIZE).map(|c| c.to_vec()).collect();
        tracing::info!(
            "Loading {} sessions via Multicall3 ({} batches of {}, concurrency={})",
            session_ids.len(),
            chunks.len(),
            BATCH_SIZE,
            BATCH_CONCURRENCY
        );

        let chunk_results: Vec<Vec<([u8; 32], Result<crate::contracts::SessionInfo>)>> =
            stream::iter(chunks)
                .map(|chunk| async move { contracts.get_sessions_multicall_chunk(&chunk).await })
                .buffer_unordered(BATCH_CONCURRENCY)
                .collect()
                .await;
        let results: Vec<_> = chunk_results.into_iter().flatten().collect();

        let mut newly_closed: Vec<[u8; 32]> = Vec::new();

        for (session_id, result) in results {
            let id_hex = format!("0x{}", hex::encode(session_id));

            match result {
                Ok(info) => {
                    let stake_wei: u128 = info.stake.try_into().unwrap_or(0);
                    let stake_mor = stake_wei as f64 / 1e18;

                    if !info.closed_at.is_zero() {
                        stats.closed += 1;
                        stats.closed_stake += stake_mor;
                        newly_closed.push(session_id);
                        tracing::debug!(
                            "Session {}: CLOSED (stake: {:.4} MOR)",
                            &id_hex[..10],
                            stake_mor
                        );
                        continue;
                    }

                    let ends_at: u64 = info.ends_at.try_into().unwrap_or(u64::MAX);

                    if ends_at < now {
                        stats.expired += 1;
                        stats.expired_stake += stake_mor;
                        let expired_ago = now - ends_at;
                        let hours_ago = expired_ago / 3600;
                        tracing::debug!(
                            "Session {}: EXPIRED {}h ago (stake: {:.4} MOR - RECLAIMABLE!)",
                            &id_hex[..10],
                            hours_ago,
                            stake_mor
                        );
                        pool.expired.push(ExpiredSession {
                            id: id_hex.clone(),
                            model_id: format!("0x{}", hex::encode(info.model_id)),
                            provider: format!("{:?}", info.provider),
                            stake_mor,
                            expired_hours_ago: hours_ago,
                        });
                        pool.expired_stake += stake_mor;
                        continue;
                    }

                    stats.active += 1;
                    stats.active_stake += stake_mor;

                    let session = Session {
                        id: id_hex.clone(),
                        provider: info.provider.to_string().to_lowercase(),
                        model_id: format!("0x{}", hex::encode(info.model_id)).to_lowercase(),
                        bid_id: format!("0x{}", hex::encode(info.bid_id)).to_lowercase(),
                        opened_at: info.opened_at.try_into().unwrap_or(0),
                        expires_at: ends_at,
                        stake_amount: info.stake.to_string(),
                        price_per_second: info.price_per_second.to_string(),
                        provider_endpoint: String::new(),
                        in_use: false,
                        source: SessionSource::Cached,
                    };
                    tracing::debug!(
                        "Session {}: provider={:?}, model_id=0x{}..., bid_id=0x{}..., expires={}",
                        &id_hex[..10],
                        info.provider,
                        hex::encode(&info.model_id[..4]),
                        hex::encode(&info.bid_id[..4]),
                        ends_at
                    );
                    pool.add_session(session);
                }
                Err(e) => {
                    stats.parse_errors += 1;
                    tracing::warn!(
                        "Failed to load session {} (ABI decode or RPC error): {}",
                        &id_hex[..10],
                        e
                    );
                }
            }
        }

        tracing::info!(
            "Session loading complete: {} active ({:.4} MOR), {} expired ({:.4} MOR RECLAIMABLE), {} closed, {} parse errors",
            stats.active, stats.active_stake,
            stats.expired, stats.expired_stake,
            stats.closed,
            stats.parse_errors
        );

        // Always persist any newly discovered closed session IDs BEFORE checking
        // `stats.parse_errors` so partial progress on large wallets is never lost.
        if !newly_closed.is_empty() {
            let mut kc = known_closed;
            kc.extend(newly_closed.iter().copied());
            tracing::info!(
                "Caching {} newly-closed session IDs (total: {})",
                newly_closed.len(),
                kc.len()
            );
            crate::wallet::chain_cache::ChainSessionCache::save_closed_set(&kc);
        }

        if stats.parse_errors > 0 {
            tracing::error!(
                "❌ FAILED TO LOAD {} SESSIONS! Keeping previous session pool intact until RPC recovers.",
                stats.parse_errors
            );
            return Err(crate::error::Error::sdk(
                "session_load_incomplete",
                format!(
                    "Failed to load {} of {} sessions (RPC/decode error); refusing to overwrite active pool",
                    stats.parse_errors,
                    session_ids.len()
                ),
            ));
        }

        if stats.expired_stake > 0.0 {
            tracing::warn!(
                "⚠️  YOU HAVE {:.4} MOR IN EXPIRED SESSIONS! Close them to reclaim your MOR.",
                stats.expired_stake
            );
        }

        let model_count = pool.sessions.len();
        tracing::info!(
            "{} active across {} models ({:.1} MOR staked), {} expired ({:.1} MOR reclaimable)",
            stats.active,
            model_count,
            stats.active_stake,
            stats.expired,
            stats.expired_stake
        );

        for (model, sessions) in &pool.sessions {
            tracing::debug!("  {}: {} sessions", model, sessions.len());
        }

        Ok(pool)
    }
}
