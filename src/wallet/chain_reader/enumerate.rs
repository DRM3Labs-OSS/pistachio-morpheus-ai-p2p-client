//! Slow session-enumeration path for the chain-only wallet reader.
//!
//! Only the expired-sessions reclaim handler and the chain-session cache need
//! this fan-out; the hot dashboard balance path stays in `mod.rs`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::stream::{self, StreamExt};

use crate::contracts::SessionInfo;
use crate::error::Result;

use super::helpers::bucket_session_infos;
use super::types::SessionEnumeration;
use super::{WalletReader, MAX_PAGES, PAGE_SIZE, SESSION_FETCH_CONCURRENCY};

impl WalletReader {
    /// Same as `enumerate_sessions` but keeps the accumulator inside the
    /// deadline. If the deadline expires after some sessions have been
    /// fetched, returns those sessions with `partial = true` instead of
    /// cancelling the whole fan-out and throwing away useful work.
    pub async fn enumerate_sessions_bounded(
        &self,
        deadline: std::time::Duration,
    ) -> Result<SessionEnumeration> {
        self.enumerate_sessions_incremental(deadline).await
    }

    /// Enumerate sessions with an internal deadline and return partial
    /// results rather than cancelling the work on timeout.
    pub async fn enumerate_sessions_incremental(
        &self,
        deadline: std::time::Duration,
    ) -> Result<SessionEnumeration> {
        let (infos, partial) = self.enumerate_session_infos_incremental(deadline).await?;
        Ok(bucket_session_infos(infos, partial))
    }

    /// Enumerate full SessionInfo rows with an internal deadline. This is
    /// used by the chain-session cache, which needs model/provider fields in
    /// addition to id + stake.
    pub async fn enumerate_session_infos_incremental(
        &self,
        deadline: std::time::Duration,
    ) -> Result<(Vec<SessionInfo>, bool)> {
        self.enumerate_session_infos_filtered(deadline, &std::collections::HashSet::new())
            .await
    }

    /// Same as `enumerate_session_infos_incremental` but skips session IDs
    /// in `known_closed`. This eliminates 95%+ of `getSession` RPC calls
    /// for wallets with long histories.
    pub async fn enumerate_session_infos_filtered(
        &self,
        deadline: std::time::Duration,
        known_closed: &std::collections::HashSet<[u8; 32]>,
    ) -> Result<(Vec<SessionInfo>, bool)> {
        let started = Instant::now();
        let mut partial = false;
        let mut session_ids: Vec<[u8; 32]> = Vec::new();

        for page in 0..MAX_PAGES {
            let elapsed = started.elapsed();
            if elapsed >= deadline {
                partial = true;
                break;
            }

            let offset = page * PAGE_SIZE;
            let remaining = deadline.saturating_sub(elapsed);
            let page_result = tokio::time::timeout(
                remaining,
                self.contracts
                    .get_user_sessions(&self.wallet, offset, PAGE_SIZE),
            )
            .await;

            match page_result {
                Ok(Ok(ids)) => {
                    let short = (ids.len() as u64) < PAGE_SIZE;
                    session_ids.extend(ids);
                    if short {
                        break;
                    }
                }
                Ok(Err(e)) => {
                    if page == 0 && session_ids.is_empty() {
                        return Err(e);
                    }
                    tracing::warn!("getUserSessions page {page} failed: {e}; returning partial");
                    partial = true;
                    break;
                }
                Err(_) => {
                    partial = true;
                    break;
                }
            }
        }

        if session_ids.len() as u64 >= PAGE_SIZE * MAX_PAGES {
            tracing::warn!(
                "wallet {} has {} sessions, at or past the MAX_PAGES cap; truncating",
                self.wallet,
                session_ids.len()
            );
            partial = true;
        }

        // Morpheus returns this wallet's historical sessions oldest-first.
        // Reverse so partial snapshots preserve the sessions users can act on.
        session_ids.reverse();

        // Skip IDs already known to be closed — avoids 95%+ of getSession
        // calls for wallets with long histories.
        let total_before = session_ids.len();
        if !known_closed.is_empty() {
            session_ids.retain(|id| !known_closed.contains(id));
            let skipped = total_before - session_ids.len();
            if skipped > 0 {
                tracing::info!(
                    "Skipped {} known-closed sessions ({} remaining to check)",
                    skipped,
                    session_ids.len()
                );
            }
        }

        let contracts = Arc::clone(&self.contracts);
        let chunks: Vec<Vec<[u8; 32]>> = session_ids
            .chunks(crate::contracts::diamond::MULTICALL_SESSION_BATCH_SIZE)
            .map(|c| c.to_vec())
            .collect();
        let batch_concurrency = SESSION_FETCH_CONCURRENCY.min(4).max(1);
        let mut stream = stream::iter(chunks)
            .map(|chunk| {
                let c = Arc::clone(&contracts);
                async move { c.get_sessions_multicall_chunk(&chunk).await }
            })
            .buffer_unordered(batch_concurrency);

        let mut infos = Vec::new();
        loop {
            let elapsed = started.elapsed();
            if elapsed >= deadline {
                partial = true;
                break;
            }

            match tokio::time::timeout(deadline.saturating_sub(elapsed), stream.next()).await {
                Ok(Some(batch_results)) => {
                    for (id, res) in batch_results {
                        match res {
                            Ok(info) => infos.push(info),
                            Err(e) => {
                                tracing::debug!(
                                    "get_session({}) failed: {}",
                                    hex::encode(&id[..4]),
                                    e
                                );
                                partial = true;
                            }
                        }
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    partial = true;
                    break;
                }
            }
        }

        Ok((infos, partial))
    }

    /// Slow chain enumeration of this wallet's sessions. Paginates
    /// `getUserSessions`, fans out `get_session_raw` with bounded
    /// concurrency, buckets by refetched state so sessions that close
    /// mid-read drop out cleanly (TOCTOU-safe).
    ///
    /// Called only by the expired-reclaim handler. Hot dashboard reads
    /// should not hit this path. Prefer `enumerate_sessions_bounded`
    /// at call sites that care about an upper bound.
    pub async fn enumerate_sessions(&self) -> Result<SessionEnumeration> {
        let (infos, partial) = self
            .enumerate_session_infos_incremental(Duration::from_secs(300))
            .await?;
        Ok(bucket_session_infos(infos, partial))
    }
}
