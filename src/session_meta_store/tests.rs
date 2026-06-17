//! Tests for the session metadata cache.

use super::*;

fn mk_store() -> (tempfile::TempDir, SessionMetaStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionMetaStore::open_at(dir.path().join("test.db")).unwrap();
    (dir, store)
}

#[test]
fn upsert_and_get_roundtrip() {
    let (_dir, store) = mk_store();
    let meta = SessionMeta {
        session_id: "0xabc123".into(),
        model_name: "llama-3.3-70b".into(),
        model_id: "0xdef456".into(),
        bid_id: "0xbid789".into(),
        provider: "0xprov".into(),
        provider_endpoint: "http://provider.example.com:8080".into(),
        stake_mor: "20.0000".into(),
        ends_at: 1000,
    };
    store.upsert(&meta).unwrap();
    assert_eq!(
        store.get_model_name("0xabc123"),
        Some("llama-3.3-70b".into())
    );
    let got = store.get("0xabc123").unwrap();
    assert_eq!(got.model_name, "llama-3.3-70b");
    assert_eq!(got.ends_at, 1000);
    assert_eq!(got.provider_endpoint, "http://provider.example.com:8080");
    assert_eq!(
        store.get_provider_endpoint("0xabc123"),
        Some("http://provider.example.com:8080".into())
    );
}

#[test]
fn upsert_preserves_nonempty_on_empty_update() {
    let (_dir, store) = mk_store();
    store
        .upsert(&SessionMeta {
            session_id: "0x1".into(),
            model_name: "qwen3-235b".into(),
            model_id: "0xmodel".into(),
            bid_id: "0xbid".into(),
            provider: "0xprov".into(),
            provider_endpoint: "http://prov.example.com:3000".into(),
            stake_mor: "50.0000".into(),
            ends_at: 2000,
        })
        .unwrap();
    store
        .upsert(&SessionMeta {
            session_id: "0x1".into(),
            model_name: String::new(),
            model_id: String::new(),
            bid_id: String::new(),
            provider: String::new(),
            provider_endpoint: String::new(),
            stake_mor: "0".into(),
            ends_at: 0,
        })
        .unwrap();
    let got = store.get("0x1").unwrap();
    assert_eq!(got.model_name, "qwen3-235b");
    assert_eq!(got.model_id, "0xmodel");
    assert_eq!(got.stake_mor, "50.0000");
    assert_eq!(got.provider_endpoint, "http://prov.example.com:3000");
}

#[test]
fn batch_upsert_count() {
    let (_dir, store) = mk_store();
    let metas = vec![
        SessionMeta {
            session_id: "0xa".into(),
            model_name: "m1".into(),
            model_id: String::new(),
            bid_id: String::new(),
            provider: String::new(),
            provider_endpoint: String::new(),
            stake_mor: "10".into(),
            ends_at: 100,
        },
        SessionMeta {
            session_id: "0xb".into(),
            model_name: "m2".into(),
            model_id: String::new(),
            bid_id: String::new(),
            provider: String::new(),
            provider_endpoint: String::new(),
            stake_mor: "20".into(),
            ends_at: 200,
        },
    ];
    let count = store.upsert_batch(&metas).unwrap();
    assert_eq!(count, 2);
    assert_eq!(store.get_model_name("0xa"), Some("m1".into()));
    assert_eq!(store.get_model_name("0xb"), Some("m2".into()));
}
