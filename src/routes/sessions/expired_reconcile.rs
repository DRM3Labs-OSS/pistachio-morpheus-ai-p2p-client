//! Pure reconciliation helper for `/admin/api/sessions/expired`.
//!
//! Extracted from the Axum handler so the regression tests in
//! `tests/sessions_expired_*.rs` can drive the reconciliation directly with
//! synthetic inputs — no HTTP harness, no RPC, no live chain.
//!
//! The handler still owns the no-wallet short-circuit, the trailing sync
//! block, and the provenance signing. Everything in between — receipt
//! emission, chain merge with phantom filter, chain-only emission, the
//! total-reclaimable computation, the list-clear gate, the partial flag —
//! lives here.
//!
//! ## Chain-view semantics (v0.11.17 step 3)
//!
//! `chain_view` is the authoritative on-chain claimable enumeration. It is
//! `Some(e)` only when enumeration completed cleanly: `chain_enum` is Some
//! AND `chain_enum.partial` is false. Partial enumeration is useful positive
//! evidence for rows it did return, but it is NOT absence proof.
//!
//! - Local receipt rows are never actionable by themselves. They emit only
//!   when a chain enumeration, even a partial one, contains the same chain
//!   session id as claimable.
//! - chain rows are filtered by authoritative full-chain enumeration when
//!   present. In degraded mode the handler should pass in only chain rows it
//!   has already verified with direct `getSession()` reads.
//! - Chain-only emission runs whenever `chain_view.is_some()`, regardless
//!   of whether chain was reachable.
//! - `total_reclaimable` sums `chain_view.claimable[*].stake` directly
//!   (wei to MOR). Without a full chain view it sums emitted verified rows.
//! - List-clear gate fires only on `chain_view.is_some() && total < 0.0001`.
//! - `partial = chain_enum.is_none() || chain_enum.partial || chain.is_none()`.
//!
//! Receipts-by-id join is gone: receipts are keyed by tx_hash, not chain
//! session_id, so the lookup never matched. Schema migration is deferred
//! to v0.11.18.

use std::collections::{HashMap, HashSet};

use crate::receipt_store::SessionReceipt;
use crate::wallet::{ChainWalletData, EnumeratedSession, SessionEnumeration};

use super::expired_reconcile_emit::{
    emit_chain_merge_rows, emit_chain_only_rows, emitted_stake_mor, stake_wei_to_mor_f64,
};

/// Inputs for `reconcile_expired`.
pub struct ExpiredReconcileInput<'a> {
    pub now: u64,
    pub local_expired: &'a [SessionReceipt],
    pub chain: Option<&'a ChainWalletData>,
    pub chain_enum: Option<&'a SessionEnumeration>,
    pub bid_names: &'a HashMap<String, String>,
    pub resolve_model: &'a dyn Fn(&str) -> String,
    /// Lookup model name from persistent session metadata store by session ID.
    pub resolve_session_meta: &'a dyn Fn(&str) -> Option<String>,
}

/// Output of `reconcile_expired`.
pub struct ExpiredReconcileOutput {
    pub expired: Vec<serde_json::Value>,
    pub total_reclaimable: f64,
    pub partial: bool,
}

/// Fold local receipts + chain's claimable list + chain enumeration into the
/// JSON-shaped rows the handler returns, plus the aggregate stake total and
/// the `partial` signal.
pub fn reconcile_expired(input: ExpiredReconcileInput<'_>) -> ExpiredReconcileOutput {
    let ExpiredReconcileInput {
        now,
        local_expired,
        chain,
        chain_enum,
        bid_names,
        resolve_model,
        resolve_session_meta,
    } = input;
    let now_i = now as i64;

    // Dedupe chain's claimable list against our local receipts by chain
    // session id (what chain keys on). For rows not yet linked by the
    // reconciler we fall back to the PK (tx hash) — those won't match
    // anything on chain's side, which is fine: they'll just pass through
    // as an extra "receipt" row the UI can cross-reference once the
    // reconciler fills in chain_session_id on the next pass.
    // chain_view: only the non-partial chain enumeration is authoritative
    // enough to filter chain or clear the list. Partial enumeration still
    // contains real chain rows, so we can append chain-only rows from it,
    // but we must not use it as absence proof.
    let chain_view: Option<&SessionEnumeration> = chain_enum.filter(|e| !e.partial);
    let chain_rows: Option<&SessionEnumeration> = chain_enum;
    let chain_claimable_ids_any: Option<HashSet<String>> = chain_rows.map(|e| {
        e.claimable
            .iter()
            .map(|s| format!("0x{}", hex::encode(s.id)).to_lowercase())
            .collect()
    });
    let chain_claimable_ids: Option<HashSet<String>> = chain_view.map(|e| {
        e.claimable
            .iter()
            .map(|s| format!("0x{}", hex::encode(s.id)).to_lowercase())
            .collect()
    });

    let mut expired_json: Vec<serde_json::Value> = Vec::new();

    // Behavior 2: local-receipt emission. Receipts are local memory, not
    // current chain truth. Emit a receipt row only when the current chain
    // enumeration positively returned that same chain session id as claimable.
    let mut emitted_local_ids: HashSet<String> = HashSet::new();
    for r in local_expired {
        let session_id_out = r.chain_session_id.as_deref().unwrap_or(&r.session_id);
        let sid_lc = session_id_out.to_lowercase();
        if !chain_claimable_ids_any
            .as_ref()
            .is_some_and(|ids| ids.contains(&sid_lc))
        {
            continue;
        }
        let resolved = resolve_model(&r.model_id);
        let display_name = if resolved.starts_with("0x") && resolved.len() > 20 {
            bid_names
                .get(&r.model_id)
                .cloned()
                .unwrap_or_else(|| "Unknown".to_string())
        } else {
            resolved
        };
        let expired_ago = (now_i - r.ends_at as i64).max(0);
        let hours_ago = (expired_ago / 3600) as u64;
        expired_json.push(serde_json::json!({
            "sessionId": session_id_out,
            "modelId": r.model_id,
            "modelName": display_name,
            "modelUnknown": display_name == "Unknown",
            "stakeMor": r.stake_mor,
            "expiredHoursAgo": hours_ago,
            "source": "receipt",
        }));
        emitted_local_ids.insert(sid_lc);
    }

    // Behavior 3: chain merge with phantom filter.
    let emitted_from_chain = if let Some(chain) = chain {
        emit_chain_merge_rows(
            &mut expired_json,
            chain,
            &emitted_local_ids,
            &chain_claimable_ids,
            bid_names,
            resolve_model,
            now_i,
        )
    } else {
        HashSet::new()
    };

    // Behavior 4: chain-only emission. Hoisted out of the chain branch
    // (Step 3b.i) so it runs whenever chain_view is authoritative — even
    // if chain is unreachable. Stake comes from EnumeratedSession.stake,
    // not a "0.0000" placeholder.
    if let Some(cv) = chain_rows {
        emit_chain_only_rows(
            &mut expired_json,
            cv,
            &emitted_local_ids,
            &emitted_from_chain,
            bid_names,
            resolve_model,
            resolve_session_meta,
            now_i,
        );
    }

    // Behavior 5: total_reclaimable.
    //   chain_view present  -> sum stakes straight from chain_view.claimable
    //   chain_view absent  -> degraded mode; sum emitted rows only. The
    //                         handler is responsible for verifying any chain
    //                         rows before passing them here.
    let emitted_total = emitted_stake_mor(&expired_json);
    let total_reclaimable: f64 = if let Some(cv) = chain_view {
        cv.claimable
            .iter()
            .map(|s: &EnumeratedSession| stake_wei_to_mor_f64(s.stake))
            .sum()
    } else {
        emitted_total
    };

    // Behavior 6: list-clear gate. Only fires on authoritative chain_view.
    // When chain is partial or absent, a "0" reading is not trustworthy
    // enough to erase rows that chain or receipts handed us.
    if chain_view.is_some() && total_reclaimable < 0.0001 {
        expired_json.clear();
    }

    // Behavior 7: partial flag.
    let partial = chain_enum.map(|e| e.partial).unwrap_or(true) || chain.is_none();

    ExpiredReconcileOutput {
        expired: expired_json,
        total_reclaimable,
        partial,
    }
}
