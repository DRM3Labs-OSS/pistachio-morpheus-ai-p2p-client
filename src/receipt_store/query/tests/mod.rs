//! Receipt store tests: helpers + link/migration paths.

mod records;

use crate::receipt_store::schema::*;
use rusqlite::Connection;
use tempfile::tempdir;

fn mk_store() -> (tempfile::TempDir, ReceiptStore) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("receipts.db");
    let store = ReceiptStore::open_at(path).unwrap();
    (dir, store)
}

fn make_open<'a>(session_id: &'a str, tx_hash: &'a str) -> OpenedReceipt<'a> {
    OpenedReceipt {
        session_id,
        chain_session_id: None,
        bid_id: "0xbid",
        provider: "0xProvIdEr",
        model_id: "0xModel",
        opened_at: 1_700_000_000,
        opened_tx_hash: tx_hash,
        opened_block: Some(12345),
        price_per_second: "0",
        stake_mor: "10.0000",
        ends_at: 1_700_001_000,
    }
}

#[test]
fn link_chain_session_id_happy_path() {
    let (_d, store) = mk_store();
    store.record_open(&make_open("0xTxA", "0xTxA")).unwrap();

    let before = store.get_by_tx_hash("0xTxA").unwrap().unwrap();
    assert_eq!(before.chain_session_id, None);

    assert!(store.link_chain_session_id("0xTxA", "0xChainA").unwrap());

    let after = store.get_by_tx_hash("0xTxA").unwrap().unwrap();
    assert_eq!(after.chain_session_id.as_deref(), Some("0xchaina"));
    let via_chain = store.get_by_chain_session_id("0xChainA").unwrap().unwrap();
    assert_eq!(via_chain.session_id, "0xtxa");
    assert_eq!(via_chain.bid_id, before.bid_id);

    assert_eq!(store.count().unwrap(), 1);
}

#[test]
fn link_chain_session_id_idempotent_and_missing() {
    let (_d, store) = mk_store();
    store.record_open(&make_open("0xTxB", "0xTxB")).unwrap();
    assert!(store.link_chain_session_id("0xTxB", "0xChainB").unwrap());
    assert!(!store.link_chain_session_id("0xTxB", "0xChainB").unwrap());
    assert!(!store
        .link_chain_session_id("0xTxNotPresent", "0xChainX")
        .unwrap());
    assert!(store
        .link_chain_session_id("0xTxB", "0xChainBPrime")
        .is_err());
}

#[test]
fn migration_v0_to_v1_adds_column_and_is_idempotent() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("legacy.db");
    {
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE session_receipts (
                session_id TEXT PRIMARY KEY,
                bid_id TEXT NOT NULL DEFAULT '',
                provider TEXT NOT NULL DEFAULT '',
                model_id TEXT NOT NULL DEFAULT '',
                opened_at INTEGER NOT NULL DEFAULT 0,
                opened_tx_hash TEXT NOT NULL DEFAULT '',
                opened_block INTEGER,
                closed_at INTEGER,
                closed_tx_hash TEXT,
                closed_block INTEGER,
                price_per_second TEXT NOT NULL DEFAULT '0',
                stake_mor TEXT NOT NULL DEFAULT '0',
                ends_at INTEGER NOT NULL DEFAULT 0
            ); PRAGMA user_version = 0;",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO session_receipts (session_id, bid_id, provider, model_id, opened_at, opened_tx_hash, stake_mor, ends_at)
             VALUES ('0xtxrich', 'bidA', 'providerA', 'modelA', 100, '0xtxrich', '20.0000', 200)",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO session_receipts (session_id, bid_id, provider, model_id, opened_at, opened_tx_hash, stake_mor, ends_at)
             VALUES ('0xchainsparse', '', '', '', 100, '0xtxrich', '0', 0)",
            [],
        ).unwrap();
    }

    let store = ReceiptStore::open_at(path.clone()).unwrap();
    let rich = store.get_by_tx_hash("0xtxrich").unwrap().unwrap();
    assert_eq!(rich.bid_id, "bidA");
    assert_eq!(rich.chain_session_id.as_deref(), Some("0xchainsparse"));
    assert_eq!(store.count().unwrap(), 1);

    drop(store);
    let store2 = ReceiptStore::open_at(path).unwrap();
    assert_eq!(store2.count().unwrap(), 1);
    let user_version: i64 = store2
        .conn
        .lock()
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(user_version, 1);
}

#[test]
fn fresh_install_ends_at_user_version_1() {
    let (_d, store) = mk_store();
    let user_version: i64 = store
        .conn
        .lock()
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(user_version, 1);
}

