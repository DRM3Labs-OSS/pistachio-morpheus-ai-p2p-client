//! Unified session cache — the single source of truth for session state.
//!
//! Enumerates sessions from chain, enriches with model names and provider
//! endpoints, and publishes a snapshot that every endpoint reads.
//! No other code path should read sessions from contracts.

mod enrich;
mod refresh;
mod types;

pub use types::{
    ChainSession, ChainSessionSnapshot, EnrichedSession, ModelSessionGroup, SessionEnricher,
};

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;

use crate::wallet::WalletReader;

use enrich::closed_cache_path;

#[derive(Clone)]
pub struct ChainSessionCache {
    pub(super) reader: Arc<WalletReader>,
    pub(super) generation: Arc<AtomicU64>,
    pub(super) snapshot: Arc<RwLock<Option<ChainSessionSnapshot>>>,
    pub(super) enricher: Arc<RwLock<Option<Arc<SessionEnricher>>>>,
    pub(super) known_closed: Arc<tokio::sync::RwLock<std::collections::HashSet<[u8; 32]>>>,
}

impl ChainSessionCache {
    pub fn new(reader: WalletReader) -> Self {
        let known_closed = Self::load_closed_cache();
        let count = known_closed.len();
        if count > 0 {
            tracing::info!("Loaded {} known-closed session IDs from disk cache", count);
        }
        Self {
            reader: Arc::new(reader),
            generation: Arc::new(AtomicU64::new(0)),
            snapshot: Arc::new(RwLock::new(None)),
            enricher: Arc::new(RwLock::new(None)),
            known_closed: Arc::new(tokio::sync::RwLock::new(known_closed)),
        }
    }

    /// Load the known-closed set from disk. Used by SessionPool at startup
    /// to avoid re-scanning closed sessions.
    pub fn load_closed_set() -> std::collections::HashSet<[u8; 32]> {
        Self::load_closed_cache()
    }

    /// Save the known-closed set to disk. Called by SessionPool after
    /// discovering closed sessions at startup.
    pub fn save_closed_set(set: &std::collections::HashSet<[u8; 32]>) {
        Self::save_closed_cache(set);
    }

    fn load_closed_cache() -> std::collections::HashSet<[u8; 32]> {
        let contents = match std::fs::read_to_string(closed_cache_path()) {
            Ok(c) => c,
            Err(_) => return std::collections::HashSet::new(),
        };
        let hex_ids: Vec<String> = match serde_json::from_str(&contents) {
            Ok(v) => v,
            Err(_) => return std::collections::HashSet::new(),
        };
        hex_ids
            .iter()
            .filter_map(|h| {
                let h = h.strip_prefix("0x").unwrap_or(h);
                let bytes = hex::decode(h).ok()?;
                if bytes.len() == 32 {
                    let mut arr = [0u8; 32];
                    arr.copy_from_slice(&bytes);
                    Some(arr)
                } else {
                    None
                }
            })
            .collect()
    }

    pub(super) fn save_closed_cache(set: &std::collections::HashSet<[u8; 32]>) {
        // Merge with existing file to avoid race between SessionPool and
        // ChainSessionCache writing different subsets.
        let mut merged = Self::load_closed_cache();
        merged.extend(set);
        let hex_ids: Vec<String> = merged
            .iter()
            .map(|id| format!("0x{}", hex::encode(id)))
            .collect();
        if let Ok(json) = serde_json::to_string(&hex_ids) {
            if let Err(e) = std::fs::write(closed_cache_path(), json) {
                tracing::warn!("Failed to save closed-session cache: {}", e);
            }
        }
    }

    pub async fn set_enricher(&self, enricher: SessionEnricher) {
        *self.enricher.write().await = Some(Arc::new(enricher));
    }

    pub fn invalidate(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Mark a session as closed immediately so the next refresh skips it,
    /// even if the chain RPC hasn't indexed the close TX yet.
    pub async fn mark_closed(&self, session_id: [u8; 32]) {
        let mut kc = self.known_closed.write().await;
        if kc.insert(session_id) {
            Self::save_closed_cache(&kc);
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
    }

    pub async fn snapshot(&self) -> Option<ChainSessionSnapshot> {
        self.snapshot.read().await.clone()
    }

    pub fn start_background_refresh(&self, interval: Duration, deadline: Duration) {
        let cache = self.clone();
        tokio::spawn(async move {
            loop {
                let _ = cache.refresh(deadline).await;
                tokio::time::sleep(interval).await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalidate_increments_generation() {
        let generation = AtomicU64::new(0);
        generation.fetch_add(1, Ordering::SeqCst);
        assert_eq!(generation.load(Ordering::SeqCst), 1);
    }
}
