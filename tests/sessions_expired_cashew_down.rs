//! Pins the "chain-only rows only emit when chain is Some" bug
//! (v0.11.17 Step 3b.i).
//!
//! When chain is unreachable but chain enumeration succeeds, the user
//! still has MOR on those claimable sessions. Today's handler emits the
//! chain-only rows only inside the `if let Some(chain)` branch, so the
//! response has `totalReclaimableMor > 0` with `count == 0` and an empty
//! list. Silent erasure in a different shape from the phantom-filter bug.
//!
//! Step 3b.i hoists the chain-only emission out of the chain branch so it
//! runs whenever chain_view is present, and reads stake straight from
//! `EnumeratedSession.stake` instead of the "0.0000" placeholder.

use alloy::primitives::U256;
use std::collections::HashMap;

use rusty_mor_staked_inference_sdk::receipt_store::SessionReceipt;
use rusty_mor_staked_inference_sdk::routes::sessions::expired_reconcile::{
    reconcile_expired, ExpiredReconcileInput,
};
use rusty_mor_staked_inference_sdk::wallet::{EnumeratedSession, SessionEnumeration};

#[test]
fn chain_claimable_surfaces_when_chain_unreachable() {
    let chain_session_id: [u8; 32] = [0xAA; 32];
    let sid_lower = format!("0x{}", hex::encode(chain_session_id));

    let chain_enum = SessionEnumeration {
        active: vec![],
        claimable: vec![EnumeratedSession {
            id: chain_session_id,
            stake: U256::from(20_000_000_000_000_000_000u128),
            model_id: [0u8; 32],
            bid_id: [0u8; 32],
            ends_at: 100,
        }],
        partial: false,
    };

    let local_expired: Vec<SessionReceipt> = Vec::new();
    let bid_names: HashMap<String, String> = HashMap::new();
    let resolve = |mid: &str| mid.to_string();

    let out = reconcile_expired(ExpiredReconcileInput {
        now: 200,
        local_expired: &local_expired,
        chain: None,
        chain_enum: Some(&chain_enum),
        bid_names: &bid_names,
        resolve_model: &resolve,
        resolve_session_meta: &|_| None,
    });

    assert_eq!(
        out.expired.len(),
        1,
        "chain-only row must emit when chain is unreachable; got {:#?}",
        out.expired,
    );

    let row = &out.expired[0];
    assert_eq!(
        row.get("source").and_then(|s| s.as_str()),
        Some("chain_only"),
        "chain-only row must carry source=chain_only",
    );
    assert_eq!(
        row.get("sessionId").and_then(|s| s.as_str()),
        Some(sid_lower.as_str()),
    );
    // Step 3b.i: stake comes from EnumeratedSession.stake, not a "0.0000"
    // placeholder.
    assert_eq!(
        row.get("stakeMor").and_then(|s| s.as_str()),
        Some("20.0000"),
        "chain-only row stake must come from EnumeratedSession.stake",
    );

    // chain-absent must also mark the response partial so the UI badges
    // that some data could not be cross-checked.
    assert!(
        out.partial,
        "partial must be true when chain is unreachable"
    );

    // And the aggregate total must come from chain stake.
    assert!(
        (out.total_reclaimable - 20.0).abs() < 1e-4,
        "total_reclaimable must sum chain stakes (got {})",
        out.total_reclaimable,
    );
}
