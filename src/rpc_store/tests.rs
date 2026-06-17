use super::*;

#[test]
fn list_empty_initially() {
    let s = RpcStore::open_in_memory().unwrap();
    assert!(s.is_empty().unwrap());
    assert!(s.list().unwrap().is_empty());
    assert!(s.load_pool_config().unwrap().is_none());
}

#[test]
fn replace_all_and_list_preserves_priority() {
    let s = RpcStore::open_in_memory().unwrap();
    let eps = vec![
        StoredRpcEndpoint {
            id: None,
            url: "https://b.example".into(),
            label: Some("b".into()),
            priority: 1,
            capabilities: vec![RpcCapability::EthCall],
            max_rps: Some(5),
        },
        StoredRpcEndpoint {
            id: None,
            url: "https://a.example".into(),
            label: Some("a".into()),
            priority: 0,
            capabilities: vec![],
            max_rps: None,
        },
    ];
    s.replace_all(&eps).unwrap();
    let listed = s.list().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].url, "https://a.example");
    assert_eq!(listed[1].url, "https://b.example");
}

#[test]
fn replace_all_is_idempotent() {
    let s = RpcStore::open_in_memory().unwrap();
    let eps = vec![StoredRpcEndpoint {
        id: None,
        url: "https://a.example".into(),
        label: None,
        priority: 0,
        capabilities: vec![],
        max_rps: None,
    }];
    s.replace_all(&eps).unwrap();
    s.replace_all(&eps).unwrap();
    assert_eq!(s.list().unwrap().len(), 1);
}

#[test]
fn clear_empties_the_store() {
    let s = RpcStore::open_in_memory().unwrap();
    s.replace_all(&[StoredRpcEndpoint {
        id: None,
        url: "https://a.example".into(),
        label: None,
        priority: 0,
        capabilities: vec![],
        max_rps: None,
    }])
    .unwrap();
    assert!(!s.is_empty().unwrap());
    s.clear().unwrap();
    assert!(s.is_empty().unwrap());
}

#[test]
fn load_pool_config_round_trips_capabilities() {
    let s = RpcStore::open_in_memory().unwrap();
    s.replace_all(&[StoredRpcEndpoint {
        id: None,
        url: "https://a.example".into(),
        label: Some("a".into()),
        priority: 0,
        capabilities: vec![RpcCapability::EthCall, RpcCapability::EthGetLogs],
        max_rps: Some(10),
    }])
    .unwrap();
    let cfg = s.load_pool_config().unwrap().unwrap();
    assert_eq!(cfg.endpoints.len(), 1);
    assert_eq!(cfg.endpoints[0].capabilities.len(), 2);
    assert!(cfg.endpoints[0]
        .capabilities
        .contains(&RpcCapability::EthGetLogs));
}
