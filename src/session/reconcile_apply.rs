//! Applies scanned `SessionOpened` / `SessionClosed` logs to the receipt store.
//! Split out of `reconcile.rs` so the pass orchestration stays compact.

use super::reconcile::ReconcileEventsReport;
use super::reconcile_rpc::EventLog;
use crate::receipt_store::{ClosedReceipt, OpenedReceipt, ReceiptStore};

/// Process opens. We don't have bid/model/stake without an expensive follow-up
/// contract read, so reconciled rows fill what we know (session_id, provider,
/// block, tx) and leave bid/model/stake blank; a later session_manager refresh
/// enriches them. The critical property is "we know this session exists on
/// chain under our wallet" — that's what the receipt records.
pub(super) fn apply_opened_logs(
    opened_logs: &[EventLog],
    receipts: &ReceiptStore,
    now: u64,
    report: &mut ReconcileEventsReport,
) {
    for log in opened_logs {
        let chain_session_id = match log.topics.get(2) {
            Some(t) if t.len() == 66 => t.to_lowercase(),
            _ => continue,
        };
        let provider = match log.topics.get(3) {
            Some(t) if t.len() == 66 => format!("0x{}", &t[26..]),
            _ => String::new(),
        };
        let tx_hash = log.transaction_hash.to_lowercase();

        // v0.11.18: first try to link the chain_session_id onto an existing
        // row by matching opened_tx_hash. When this succeeds, no duplicate
        // row is created — the rich local-open row gets its chain id set.
        match receipts.link_chain_session_id(&tx_hash, &chain_session_id) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(e) => {
                tracing::warn!(
                    chain_session = %chain_session_id,
                    tx = %tx_hash,
                    "link_chain_session_id failed: {}",
                    e
                );
                continue;
            }
        }

        // Cross-device open: no local row exists. Insert a fresh receipt
        // with both ids populated so `get_by_tx_hash` and
        // `get_by_chain_session_id` both resolve without a follow-up link.
        let r = OpenedReceipt {
            session_id: &chain_session_id, // PK convention for reconciler-only rows
            chain_session_id: Some(&chain_session_id),
            bid_id: "",
            provider: &provider,
            model_id: "",
            opened_at: now,
            opened_tx_hash: &tx_hash,
            opened_block: Some(log.block_number),
            price_per_second: "0",
            stake_mor: "0",
            ends_at: 0,
        };
        match receipts.record_open(&r) {
            Ok(()) => report.new_opens += 1,
            Err(e) => tracing::warn!(session = %chain_session_id, "record_open failed: {}", e),
        }
    }
}

/// Process closes: flip the matching row's closed_* columns. Keyed by
/// chain_session_id so both locally-opened (reconciled-then-linked) rows and
/// legacy reconciler-PK-by-chain-id rows resolve. If no row matches (close for
/// a session whose OPEN event hasn't been scanned yet), record_close returns
/// false — the next pass catches it once the OPEN event lands.
pub(super) fn apply_closed_logs(
    closed_logs: &[EventLog],
    receipts: &ReceiptStore,
    now: u64,
    report: &mut ReconcileEventsReport,
) {
    for log in closed_logs {
        let chain_session_id = match log.topics.get(2) {
            Some(t) if t.len() == 66 => t.to_lowercase(),
            _ => continue,
        };
        let r = ClosedReceipt {
            chain_session_id: &chain_session_id,
            closed_at: now,
            closed_tx_hash: &log.transaction_hash,
            closed_block: Some(log.block_number),
        };
        match receipts.record_close(&r) {
            Ok(true) => report.new_closes += 1,
            Ok(false) => {}
            Err(e) => tracing::warn!(session = %chain_session_id, "record_close failed: {}", e),
        }
    }
}
