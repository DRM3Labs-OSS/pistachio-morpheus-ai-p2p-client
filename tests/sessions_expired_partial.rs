//! Pins the "partial chain enum erases chain rows" bug (v0.11.17 Step 3b).
//!
//! Current (Step 0 extraction) behavior: the phantom filter fires whenever
//! `chain_enum` is Some, regardless of `chain_enum.partial`. A transient RPC
//! blip that sets `partial = true` and returns an incomplete claimable set
//! causes legitimate chain rows that happen to not appear in the partial
//! set to be silently dropped.
//!
//! After Step 3b, the filter only fires on a non-partial chain enum — the
//! "chain_view" definition. chain rows pass through unchanged on partial.
//! And the `partial` signal is surfaced in the reconcile output so the
//! handler can put it in the response JSON (Step 3d).

use alloy::primitives::U256;
use std::collections::HashMap;

use rusty_mor_staked_inference_sdk::receipt_store::SessionReceipt;
use rusty_mor_staked_inference_sdk::routes::sessions::expired_reconcile::{
    reconcile_expired, ExpiredReconcileInput,
};
use rusty_mor_staked_inference_sdk::wallet::{
    CacheSession, ChainWalletData, EnumeratedSession, SessionEnumeration,
};

fn id_bytes(byte: u8) -> [u8; 32] {
    [byte; 32]
}

fn id_hex(byte: u8) -> String {
    format!("0x{}", hex::encode(id_bytes(byte)))
}

fn mk_chain_session(id: &str, stake_wei: u128) -> CacheSession {
    CacheSession {
        id: id.to_string(),
        provider: "0xprovider".to_string(),
        model_id: "0xmodel".to_string(),
        model_name: "qwen3-235b".to_string(),
        bid_id: String::new(),
        stake: stake_wei.to_string(),
        stake_mor: format!("{:.4}", stake_wei as f64 / 1e18),
        opened_at: 1,
        ends_at: 100,
        closed_at: 0,
        is_active: false,
        is_claimable: true,
    }
}

fn mk_chain(claimable: Vec<CacheSession>) -> ChainWalletData {
    mk_chain_with_total(claimable, 60.0)
}

fn mk_chain_with_total(claimable: Vec<CacheSession>, claimable_f: f64) -> ChainWalletData {
    ChainWalletData {
        address: "0xwallet".to_string(),
        eth: "0".to_string(),
        mor: "0".to_string(),
        staked: "0".to_string(),
        claimable: format!("{claimable_f:.4}"),
        staked_f: 0.0,
        claimable_f,
        active_sessions: 0,
        claimable_sessions: claimable.len() as u64,
        active_session_list: Vec::new(),
        claimable_session_list: claimable,
        synced_block: 1000,
        blocks_behind: 0,
        accounting: None,
    }
}

#[test]
fn partial_chain_enum_does_not_erase_chain_rows() {
    // Chain reported two claimable sessions but flagged partial — a third
    // RPC page failed or one session_raw lookup threw. chain sees A, B, C.
    // Step 3b's fix: partial chain set is not authoritative; all three
    // chain rows must pass through.
    let chain_enum = SessionEnumeration {
        active: vec![],
        claimable: vec![
            EnumeratedSession {
                id: id_bytes(0xAA),
                stake: U256::from(20_000_000_000_000_000_000u128),
                model_id: [0u8; 32],
                bid_id: [0u8; 32],
                ends_at: 100,
            },
            EnumeratedSession {
                id: id_bytes(0xBB),
                stake: U256::from(20_000_000_000_000_000_000u128),
                model_id: [0u8; 32],
                bid_id: [0u8; 32],
                ends_at: 100,
            },
        ],
        partial: true,
    };
    let chain = mk_chain(vec![
        mk_chain_session(&id_hex(0xAA), 20_000_000_000_000_000_000),
        mk_chain_session(&id_hex(0xBB), 20_000_000_000_000_000_000),
        mk_chain_session(&id_hex(0xCC), 20_000_000_000_000_000_000),
    ]);

    let local_expired: Vec<SessionReceipt> = Vec::new();
    let bid_names: HashMap<String, String> = HashMap::new();
    let resolve = |mid: &str| mid.to_string();

    let out = reconcile_expired(ExpiredReconcileInput {
        now: 200,
        local_expired: &local_expired,
        chain: Some(&chain),
        chain_enum: Some(&chain_enum),
        bid_names: &bid_names,
        resolve_model: &resolve,
        resolve_session_meta: &|_| None,
    });

    let sources: Vec<&str> = out
        .expired
        .iter()
        .filter_map(|row| row.get("source").and_then(|s| s.as_str()))
        .collect();
    assert_eq!(
        out.expired.len(),
        3,
        "partial chain set must not erase chain rows; emitted sources: {sources:?}",
    );

    // Partial flag must propagate so the handler can badge the UI.
    assert!(
        out.partial,
        "reconcile output must carry partial=true when chain_enum.partial=true"
    );
}

#[test]
fn partial_chain_with_stale_zero_chain_aggregate_keeps_total_with_rows() {
    let chain_enum = SessionEnumeration {
        active: vec![],
        claimable: vec![],
        partial: true,
    };
    let chain = mk_chain_with_total(
        vec![
            mk_chain_session(&id_hex(0xAA), 50_000_000_000_000_000_000),
            mk_chain_session(&id_hex(0xBB), 50_000_000_000_000_000_000),
            mk_chain_session(&id_hex(0xCC), 50_000_000_000_000_000_000),
        ],
        0.0,
    );

    let local_expired: Vec<SessionReceipt> = Vec::new();
    let bid_names: HashMap<String, String> = HashMap::new();
    let resolve = |mid: &str| mid.to_string();

    let out = reconcile_expired(ExpiredReconcileInput {
        now: 200,
        local_expired: &local_expired,
        chain: Some(&chain),
        chain_enum: Some(&chain_enum),
        bid_names: &bid_names,
        resolve_model: &resolve,
        resolve_session_meta: &|_| None,
    });

    assert_eq!(out.expired.len(), 3);
    assert!(
        (out.total_reclaimable - 150.0).abs() < 1e-4,
        "partial output must not show rows with 0 total (got {})",
        out.total_reclaimable,
    );
    assert!(out.partial);
}

#[test]
fn local_receipts_do_not_become_claimable_without_chain_confirmation() {
    let receipt = SessionReceipt {
        session_id: "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        chain_session_id: Some(
            "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
        ),
        bid_id: String::new(),
        provider: String::new(),
        model_id: "0xmodel".into(),
        opened_at: 1,
        opened_tx_hash: "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        opened_block: None,
        closed_at: None,
        closed_tx_hash: None,
        closed_block: None,
        price_per_second: "0".into(),
        stake_mor: "20".into(),
        ends_at: 100,
    };

    let bid_names: HashMap<String, String> = HashMap::new();
    let resolve = |mid: &str| mid.to_string();

    let out = reconcile_expired(ExpiredReconcileInput {
        now: 200,
        local_expired: &[receipt],
        chain: None,
        chain_enum: None,
        bid_names: &bid_names,
        resolve_model: &resolve,
        resolve_session_meta: &|_| None,
    });

    assert_eq!(
        out.expired.len(),
        0,
        "stale local receipts must not be rendered as reclaimable MOR without chain confirmation",
    );
    assert_eq!(out.total_reclaimable, 0.0);
    assert!(out.partial);
}
