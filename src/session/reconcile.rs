//! Chain-event reconcile task for local session receipts.
//!
//! Doctrine: chain is the cache, not the truth. This task periodically scans
//! the chain via `eth_getLogs` for our wallet's `SessionOpened`/`SessionClosed`
//! events not yet recorded locally:
//!
//!   * Unknown `SessionOpened` → opened from another device. We insert a receipt
//!     so the local UI shows it without waiting for chain.
//!   * Local open + chain shows closed → we missed the close (restart, other
//!     device). We mark the receipt closed from chain data.
//!
//! It never mutates chain state or the legacy `SessionPool`; its only job is to
//! keep `session_receipts` aligned with the chain. The wire calls live in
//! `reconcile_rpc`.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

use super::reconcile_apply::{apply_closed_logs, apply_opened_logs};
use super::reconcile_rpc::{eth_block_number, eth_get_logs_json, pad_address_topic};
use crate::contracts::DIAMOND_ADDRESS;
use crate::receipt_store::ReceiptStore;

/// Morpheus SessionOpened(address indexed user, bytes32 indexed sessionId, address indexed provider).
pub const SESSION_OPENED_TOPIC: &str =
    "0x2bd7c890baf595977d256a6e784512c873ac58ba612b4895dbb7f784bfbf4839";
/// Morpheus SessionClosed(address indexed user, bytes32 indexed sessionId, address indexed provider).
pub const SESSION_CLOSED_TOPIC: &str =
    "0x337fbb0a41a596db800dc836595a57815f967185e3596615c646f2455ac3914a";

/// Default interval between reconcile passes.
pub const DEFAULT_INTERVAL_SECS: u64 = 45;

/// Maximum block range to scan per eth_getLogs call.
/// Base mainnet is ~2s/block → 5000 blocks ≈ 2.8 hours of history.
/// Kept small so a slow RPC doesn't time out on wide scans.
const MAX_BLOCK_SPAN: u64 = 5000;

/// How far behind head we are willing to start scanning on a cold boot.
/// 30 days at 2s/block ≈ 1.3M blocks. Users with older unrecorded opens
/// can backfill via a manual tool if needed; the task itself stays cheap.
const COLD_START_LOOKBACK: u64 = 40_000;

/// A single reconcile pass result, exposed for tests and diagnostics.
#[derive(Debug, Default, Clone)]
pub struct ReconcileEventsReport {
    pub new_opens: u32,
    pub new_closes: u32,
    pub scanned_to_block: u64,
    pub rpc_reachable: bool,
}

/// Starts a tokio task that reconciles the receipt store against chain events
/// every `interval_secs`. The task stops when the returned `Notify` is notified
/// (or when the handle is dropped and the runtime shuts down).
pub fn start(
    rpc_url: String,
    wallet_address: String,
    receipts: Arc<ReceiptStore>,
    interval_secs: u64,
) -> Arc<Notify> {
    let stop = Arc::new(Notify::new());
    let stop_clone = stop.clone();
    tokio::spawn(async move {
        let mut next_from_block = match receipts.max_opened_block() {
            Ok(0) => 0u64,
            Ok(b) => b.saturating_add(1),
            Err(e) => {
                tracing::warn!("receipt_store.max_opened_block failed at boot: {}", e);
                0
            }
        };

        let mut interval = tokio::time::interval(Duration::from_secs(interval_secs.max(10)));
        // First tick is immediate; we want a pass right on start.
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = interval.tick() => {
                    match reconcile_once(&rpc_url, &wallet_address, &receipts, next_from_block).await {
                        Ok(report) => {
                            if report.rpc_reachable {
                                // Advance the cursor only on successful scans.
                                // Report.scanned_to_block is the inclusive upper bound.
                                next_from_block = report.scanned_to_block.saturating_add(1);
                            }
                            if report.new_opens > 0 || report.new_closes > 0 {
                                tracing::info!(
                                    new_opens = report.new_opens,
                                    new_closes = report.new_closes,
                                    scanned_to = report.scanned_to_block,
                                    "session.reconcile: applied chain events to receipts",
                                );
                            } else {
                                tracing::debug!(
                                    scanned_to = report.scanned_to_block,
                                    "session.reconcile: no new events",
                                );
                            }
                        }
                        Err(e) => {
                            tracing::warn!("session.reconcile pass failed: {}", e);
                        }
                    }
                }
                _ = stop_clone.notified() => {
                    tracing::info!("session.reconcile: shutdown requested");
                    break;
                }
            }
        }
    });
    stop
}

/// One reconcile pass. Public so tests (and manual ops) can drive it directly.
///
/// `from_block_hint` is a suggestion: we use it if it's past
/// `max_opened_block()` - COLD_START_LOOKBACK, else we clip down to a sane
/// cold-start window. This prevents a fresh install from scanning Base from
/// genesis.
pub async fn reconcile_once(
    rpc_url: &str,
    wallet_address: &str,
    receipts: &ReceiptStore,
    from_block_hint: u64,
) -> Result<ReconcileEventsReport, String> {
    let mut report = ReconcileEventsReport::default();

    // Get chain head.
    let head = match eth_block_number(rpc_url).await {
        Ok(h) => {
            report.rpc_reachable = true;
            h
        }
        Err(e) => return Err(format!("eth_blockNumber: {e}")),
    };

    // Decide our scan lower bound.
    let cold_floor = head.saturating_sub(COLD_START_LOOKBACK);
    let from = from_block_hint.max(cold_floor);
    if from > head {
        // Nothing new yet.
        report.scanned_to_block = head;
        return Ok(report);
    }

    // Cap the scan width so a slow RPC doesn't time us out.
    let to = head.min(from.saturating_add(MAX_BLOCK_SPAN));

    // user topic is 32-byte padded lowercase hex address.
    let user_topic = pad_address_topic(wallet_address);

    // Pull BOTH event types in ONE `eth_getLogs` call via topic0 OR-array
    // (cuts reconcile log RPC demand in half) through the capability-aware pool.
    let combined_topics = vec![
        serde_json::json!([SESSION_OPENED_TOPIC, SESSION_CLOSED_TOPIC]),
        serde_json::json!(user_topic),
    ];
    let all_logs = eth_get_logs_json(rpc_url, DIAMOND_ADDRESS, from, to, combined_topics)
        .await
        .map_err(|e| format!("eth_getLogs(opened|closed): {e}"))?;

    let mut opened_logs = Vec::new();
    let mut closed_logs = Vec::new();
    for log in all_logs {
        let t0 = log.topics.first().map(|s| s.as_str()).unwrap_or("");
        if t0.eq_ignore_ascii_case(SESSION_OPENED_TOPIC) {
            opened_logs.push(log);
        } else if t0.eq_ignore_ascii_case(SESSION_CLOSED_TOPIC) {
            closed_logs.push(log);
        }
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    apply_opened_logs(&opened_logs, receipts, now, &mut report);
    apply_closed_logs(&closed_logs, receipts, now, &mut report);

    report.scanned_to_block = to;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_constants_are_32_bytes() {
        assert_eq!(SESSION_OPENED_TOPIC.len(), 66);
        assert_eq!(SESSION_CLOSED_TOPIC.len(), 66);
    }
}
