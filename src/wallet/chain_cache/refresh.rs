//! The chain enumeration + enrichment refresh that publishes a snapshot.

use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime};

use alloy::primitives::U256;

use super::enrich::{enrich, group_by_model};
use super::types::{ChainSession, ChainSessionSnapshot};
use super::ChainSessionCache;

impl ChainSessionCache {
    pub async fn refresh(&self, deadline: Duration) -> bool {
        let generation_at_start = self.generation.load(Ordering::SeqCst);
        let known = self.known_closed.read().await.clone();
        let (infos, partial) = match self
            .reader
            .enumerate_session_infos_filtered(deadline, &known)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("chain session cache refresh failed: {}", e);
                return false;
            }
        };

        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let now_u256 = U256::from(now_secs);
        let mut active = Vec::new();
        let mut claimable = Vec::new();
        let mut new_closed: Vec<[u8; 32]> = Vec::new();

        for info in infos {
            if info.closed_at != U256::ZERO {
                new_closed.push(info.id);
                continue;
            }
            let session = ChainSession {
                id: info.id,
                provider: info.provider,
                model_id: info.model_id,
                bid_id: info.bid_id,
                stake: info.stake,
                price_per_second: info.price_per_second,
                opened_at: info.opened_at,
                ends_at: info.ends_at,
            };
            if session.ends_at > now_u256 {
                active.push(session);
            } else {
                claimable.push(session);
            }
        }

        // Persist newly discovered closed sessions so future refreshes skip them
        if !new_closed.is_empty() {
            let mut kc = self.known_closed.write().await;
            let before = kc.len();
            kc.extend(new_closed);
            let added = kc.len() - before;
            if added > 0 {
                tracing::info!(
                    "Added {} newly-closed sessions to skip cache (total: {})",
                    added,
                    kc.len()
                );
                Self::save_closed_cache(&kc);
            }
        }

        if self.generation.load(Ordering::SeqCst) != generation_at_start {
            return false;
        }

        // Enrich with resolved names and endpoints
        let enricher_guard = self.enricher.read().await;
        let has_enricher = enricher_guard.is_some();
        let (enriched_active, enriched_claimable, by_model) =
            if let Some(ref enricher) = *enricher_guard {
                let ea = enrich(&active, enricher).await;
                let ec = enrich(&claimable, enricher).await;
                let groups = group_by_model(&ea);
                (ea, ec, groups)
            } else {
                (Vec::new(), Vec::new(), Vec::new())
            };
        drop(enricher_guard);

        tracing::info!(
            "Chain cache refresh: {} active, {} claimable, enricher={}, {} by_model groups, gen={}",
            active.len(),
            claimable.len(),
            has_enricher,
            by_model.len(),
            generation_at_start,
        );
        for g in &by_model {
            tracing::info!(
                "  by_model: name={} id={}... lanes={}",
                g.model_name,
                &g.model_id_hex[..14],
                g.lane_count,
            );
        }
        for s in &enriched_active {
            tracing::info!(
                "  enriched_active: name={} id={}...",
                s.model_name,
                &s.model_id_hex[..14],
            );
        }

        let total_staked_mor: f64 = enriched_active.iter().map(|s| s.stake_mor).sum();
        let total_reclaimable_mor: f64 = enriched_claimable.iter().map(|s| s.stake_mor).sum();
        let active_count = active.len();
        let claimable_count = claimable.len();

        let mut guard = self.snapshot.write().await;
        if self.generation.load(Ordering::SeqCst) != generation_at_start {
            return false;
        }

        *guard = Some(ChainSessionSnapshot {
            generation: generation_at_start,
            refreshed_at: SystemTime::now(),
            partial,
            active,
            claimable,
            enriched_active,
            enriched_claimable,
            by_model,
            total_staked_mor,
            total_reclaimable_mor,
            active_count,
            claimable_count,
        });
        true
    }
}
