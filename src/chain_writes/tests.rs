//! Tests for the chain-write ledger.

use super::*;
use tempfile::NamedTempFile;

fn open_temp() -> (ChainWriteStore, NamedTempFile) {
    let tmp = NamedTempFile::new().unwrap();
    let store = ChainWriteStore::open_at(tmp.path().to_path_buf()).unwrap();
    (store, tmp)
}

#[test]
fn record_then_mark_roundtrip() {
    let (s, _tmp) = open_temp();
    let id = s
        .record(
            ChainWriteKind::CloseSingle,
            "0xwallet_for_chainwrites_test",
            Some("0xsession"),
            "0xtxhash",
            Some("op_test"),
            Some(&serde_json::json!({"stakeMor": "100.0"})),
        )
        .unwrap();
    let got = s.get(&id).unwrap().unwrap();
    assert_eq!(got.kind, "close_single");
    assert!(got.chain_confirmed_at.is_some());
    assert!(got.chain_reflected_at.is_none());

    // list_unreflected returns this row
    let un = s.list_unreflected("0xwallet_for_chainwrites_test").unwrap();
    assert!(un.iter().any(|r| r.id == id));

    // touch_checked doesn't flip reflected
    s.touch_checked(&id).unwrap();
    let got = s.get(&id).unwrap().unwrap();
    assert!(got.chain_last_checked_at.is_some());
    assert!(got.chain_reflected_at.is_none());

    // mark_reflected flips it
    assert!(s.mark_reflected(&id).unwrap());
    let got = s.get(&id).unwrap().unwrap();
    assert!(got.chain_reflected_at.is_some());

    // second mark is no-op
    assert!(!s.mark_reflected(&id).unwrap());
}
