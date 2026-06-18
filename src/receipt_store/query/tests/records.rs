//! Receipt store tests: record/list/lookup paths.

use super::{make_open, mk_store};
use crate::receipt_store::schema::*;

#[test]
fn record_then_get_roundtrip() {
    let (_d, store) = mk_store();
    let r = make_open("0xAaBb", "0xTx1");
    store.record_open(&r).unwrap();

    let got = store.get("0xaabb").unwrap().unwrap();
    assert_eq!(got.session_id, "0xaabb");
    assert_eq!(got.provider, "0xprovider");
    assert_eq!(got.model_id, "0xmodel");
    assert_eq!(got.opened_tx_hash, "0xTx1");
    assert_eq!(got.opened_block, Some(12345));
    assert!(got.closed_at.is_none());
}

#[test]
fn record_open_is_idempotent() {
    let (_d, store) = mk_store();
    let r = make_open("0xsess", "0xTx1");
    store.record_open(&r).unwrap();
    store.record_open(&r).unwrap();
    assert_eq!(store.count().unwrap(), 1);
}

#[test]
fn record_close_flips_fields() {
    let (_d, store) = mk_store();
    store.record_open(&make_open("0xsess", "0xsess")).unwrap();
    store.link_chain_session_id("0xsess", "0xChain").unwrap();

    let changed = store
        .record_close(&ClosedReceipt {
            chain_session_id: "0xChain",
            closed_at: 1_700_000_500,
            closed_tx_hash: "0xCloseTx",
            closed_block: Some(12400),
        })
        .unwrap();
    assert!(changed);

    let got = store.get_by_chain_session_id("0xchain").unwrap().unwrap();
    assert_eq!(got.closed_at, Some(1_700_000_500));
    assert_eq!(got.closed_tx_hash.as_deref(), Some("0xCloseTx"));
    assert_eq!(got.closed_block, Some(12400));
}

#[test]
fn record_close_second_time_is_noop() {
    let (_d, store) = mk_store();
    store.record_open(&make_open("0xsess", "0xsess")).unwrap();
    store.link_chain_session_id("0xsess", "0xChain").unwrap();
    store
        .record_close(&ClosedReceipt {
            chain_session_id: "0xChain",
            closed_at: 10,
            closed_tx_hash: "0xA",
            closed_block: Some(1),
        })
        .unwrap();
    let second = store
        .record_close(&ClosedReceipt {
            chain_session_id: "0xChain",
            closed_at: 20,
            closed_tx_hash: "0xB",
            closed_block: Some(2),
        })
        .unwrap();
    assert!(!second, "second close should not overwrite");

    let got = store.get_by_chain_session_id("0xchain").unwrap().unwrap();
    assert_eq!(got.closed_tx_hash.as_deref(), Some("0xA"));
}

#[test]
fn record_close_without_chain_link_is_noop() {
    let (_d, store) = mk_store();
    store.record_open(&make_open("0xtx", "0xtx")).unwrap();
    let changed = store
        .record_close(&ClosedReceipt {
            chain_session_id: "0xchainUnknown",
            closed_at: 10,
            closed_tx_hash: "0xA",
            closed_block: Some(1),
        })
        .unwrap();
    assert!(!changed);
    let got = store.get_by_tx_hash("0xtx").unwrap().unwrap();
    assert!(got.closed_at.is_none());
}

#[test]
fn set_opened_block_if_unset_only_fills_null() {
    let (_d, store) = mk_store();
    let mut r = make_open("0xtx", "0xtx");
    r.opened_block = None;
    store.record_open(&r).unwrap();
    store.set_opened_block_if_unset("0xtx", 42).unwrap();
    assert_eq!(
        store.get_by_tx_hash("0xtx").unwrap().unwrap().opened_block,
        Some(42)
    );
    store.set_opened_block_if_unset("0xtx", 99).unwrap();
    assert_eq!(
        store.get_by_tx_hash("0xtx").unwrap().unwrap().opened_block,
        Some(42)
    );
}

#[test]
fn list_open_and_active_and_expired() {
    let (_d, store) = mk_store();
    let mut a = make_open("0xactive", "0xT1");
    a.ends_at = 2_000_000_000;
    store.record_open(&a).unwrap();
    let mut e = make_open("0xexpired", "0xT2");
    e.ends_at = 1_500_000_000;
    store.record_open(&e).unwrap();
    let mut c = make_open("0xclosed", "0xclosed");
    c.ends_at = 2_000_000_000;
    store.record_open(&c).unwrap();
    store.link_chain_session_id("0xclosed", "0xchainC").unwrap();
    store
        .record_close(&ClosedReceipt {
            chain_session_id: "0xchainC",
            closed_at: 1_700_000_001,
            closed_tx_hash: "0xTC",
            closed_block: Some(99),
        })
        .unwrap();

    let now = 1_700_000_000u64;
    let open = store.list_open().unwrap();
    assert_eq!(open.len(), 2);
    let active = store.list_active(now).unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].session_id, "0xactive");
    let expired = store.list_expired(now).unwrap();
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].session_id, "0xexpired");
}

#[test]
fn max_opened_block_tracks_highest() {
    let (_d, store) = mk_store();
    let mut r1 = make_open("0xa", "0xT");
    r1.opened_block = Some(100);
    store.record_open(&r1).unwrap();
    let mut r2 = make_open("0xb", "0xT");
    r2.opened_block = Some(250);
    store.record_open(&r2).unwrap();
    let mut r3 = make_open("0xc", "0xT");
    r3.opened_block = Some(175);
    store.record_open(&r3).unwrap();
    assert_eq!(store.max_opened_block().unwrap(), 250);
}

#[test]
fn max_opened_block_is_zero_when_empty() {
    let (_d, store) = mk_store();
    assert_eq!(store.max_opened_block().unwrap(), 0);
}

#[test]
fn case_insensitive_lookup() {
    let (_d, store) = mk_store();
    store.record_open(&make_open("0xABCDEF", "0xT")).unwrap();
    assert!(store.get("0xabcdef").unwrap().is_some());
    assert!(store.get("0xAbCdEf").unwrap().is_some());
}

#[test]
fn list_all_limits_rows() {
    let (_d, store) = mk_store();
    for i in 0..5 {
        let id = format!("0x{:064x}", i);
        let r = make_open(&id, "0xT");
        store.record_open(&r).unwrap();
    }
    assert_eq!(store.list_all(3).unwrap().len(), 3);
    assert_eq!(store.list_all(100).unwrap().len(), 5);
}
