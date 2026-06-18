//! Chain write reconciliation (no-op).
//!
//! All data now comes from RPC directly. No external indexer to reconcile against.

use std::sync::Arc;

use crate::chain_writes::ChainWriteStore;

#[derive(Debug, Clone)]
pub struct ReconcileReport {
    pub checked: u32,
    pub newly_reflected: u32,
    pub still_pending: u32,
}

pub async fn reconcile_once(
    _cache_url: &str,
    _wallet: &str,
    _writes: &ChainWriteStore,
) -> ReconcileReport {
    ReconcileReport {
        checked: 0,
        newly_reflected: 0,
        still_pending: 0,
    }
}

pub fn start_ticker(
    _cache_url: String,
    _wallet: String,
    _writes: Arc<ChainWriteStore>,
    _interval_secs: u64,
) {
}
