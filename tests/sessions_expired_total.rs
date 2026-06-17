//! Pins the "receipts-by-id join always returns 0" bug (v0.11.17 Step 3b).
//!
//! Current receipts are stored keyed by the tx_hash of the open (see
//! `src/routes/sessions/mod.rs::create_session` where `session_id` gets set
//! to the returned tx hash). The on-chain session id is a different 32-byte
//! value surfaced only via chain or chain enumeration. The handler's
//! receipts-by-id join therefore never matches, so `total_reclaimable`
//! always came back 0 even when the chain said otherwise.
//!
//! After Step 3b the helper sums stakes directly from `chain_view.claimable`
//! and the receipt join is deleted. (The tx_hash-vs-chain-session-id
//! schema mismatch itself is a separate latent bug fixed in v0.11.18.)

use alloy::primitives::U256;
use std::collections::HashMap;

use rusty_mor_staked_inference_sdk::receipt_store::SessionReceipt;
use rusty_mor_staked_inference_sdk::routes::sessions::expired_reconcile::{
    reconcile_expired, ExpiredReconcileInput,
};
use rusty_mor_staked_inference_sdk::wallet::{EnumeratedSession, SessionEnumeration};

#[test]
fn total_reclaimable_comes_from_chain_stake_not_receipt_join() {
    // Chain enumeration says this exact session id has 20 MOR staked.
    let chain_session_id: [u8; 32] = [0x42; 32];

    // Existing receipt for the same open, but keyed by tx_hash (the actual
    // schema today). A join on `session_id` cannot bridge these, which is
    // why the previous handler returned 0.0 in this scenario.
    let receipt = SessionReceipt {
        session_id: "0xa1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2".into(),
        chain_session_id: None,
        bid_id: String::new(),
        provider: String::new(),
        model_id: String::new(),
        opened_at: 1,
        opened_tx_hash: "0xa1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2".into(),
        opened_block: None,
        closed_at: None,
        closed_tx_hash: None,
        closed_block: None,
        price_per_second: "0".into(),
        stake_mor: "20".into(),
        ends_at: 100,
    };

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

    // The receipt is intentionally constructed but NOT passed to the helper.
    // It demonstrates the tx_hash-vs-session_id schema mismatch that Step 3b
    // side-stepped by summing stakes directly from chain_view.claimable.
    let _unused_receipt = receipt;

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

    assert!(
        (out.total_reclaimable - 20.0).abs() < 1e-4,
        "total_reclaimable must come from chain stake, not receipts join (got {})",
        out.total_reclaimable,
    );
}
