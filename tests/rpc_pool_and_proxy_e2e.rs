//! End-to-end integration tests for Pistachio's zero-cost Base RPC architecture:
//! - Multi-endpoint HTTP failover on 429 (both Alloy reads & writes)
//! - Capability-aware routing (`eth_getLogs` skips endpoints without `EthGetLogs`)
//! - Read-through TTL cache + singleflight request coalescing
//! - Idempotent `eth_sendRawTransaction` `"already known"` handling
//! - Local cached Base JSON-RPC proxy (`pistachio::rpc::proxy`)

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use alloy::primitives::Address;
use alloy::providers::{Provider, ProviderBuilder};
use alloy::rpc::client::RpcClient;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use drm3_rpc_pool::{RpcCapability, RpcEndpoint, RpcPoolConfig};
use pistachio::rpc::proxy::{build_proxy_router, RpcProxyState};
use pistachio::rpc::{build_async_pool, PoolAlloyTransport, RpcReadCache};
use serde_json::{json, Value};
use sha3::{Digest, Keccak256};
use tokio::net::TcpListener;

#[derive(Clone)]
struct MockRpcState {
    calls: Arc<AtomicUsize>,
    always_429: bool,
    reject_logs: bool,
    already_known_tx: bool,
    jsonrpc_rate_limit: bool,
    revert_eth_call: bool,
}

async fn start_mock_rpc(
    always_429: bool,
    reject_logs: bool,
    already_known_tx: bool,
) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    start_mock_rpc_ex(always_429, reject_logs, already_known_tx, false, false).await
}

async fn start_mock_rpc_ex(
    always_429: bool,
    reject_logs: bool,
    already_known_tx: bool,
    jsonrpc_rate_limit: bool,
    revert_eth_call: bool,
) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let state = MockRpcState {
        calls: Arc::clone(&calls),
        always_429,
        reject_logs,
        already_known_tx,
        jsonrpc_rate_limit,
        revert_eth_call,
    };
    let app = Router::new()
        .route("/", post(handle_mock_rpc))
        .with_state(state);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{}", addr), calls, handle)
}

async fn handle_mock_rpc(
    State(st): State<MockRpcState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    st.calls.fetch_add(1, Ordering::SeqCst);
    if st.always_429 {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "rate limited 429" })),
        )
            .into_response();
    }

    let id = body.get("id").cloned().unwrap_or(json!(1));
    let method = body.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = body.get("params").cloned().unwrap_or(json!([]));

    if st.jsonrpc_rate_limit {
        return (
            StatusCode::OK,
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32005, "message": "request rate limit exceeded" }
            })),
        )
            .into_response();
    }

    if method == "eth_call" && st.revert_eth_call {
        return (
            StatusCode::OK,
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": 3, "message": "execution reverted", "data": "0x63e209ea" }
            })),
        )
            .into_response();
    }

    if method == "eth_getLogs" && st.reject_logs {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "eth_getLogs rate limited" })),
        )
            .into_response();
    }

    if method == "eth_sendRawTransaction" && st.already_known_tx {
        return (
            StatusCode::OK,
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32000, "message": "already known" }
            })),
        )
            .into_response();
    }

    let result = match method {
        "eth_chainId" => json!("0x2105"),
        "eth_blockNumber" => json!("0x4592000"),
        "eth_getBalance" => json!("0xde0b6b3a7640000"), // 1 ETH
        "eth_getLogs" => json!([
            {
                "topics": ["0x2bd7c890baf595977d256a6e784512c873ac58ba612b4895dbb7f784bfbf4839"],
                "transactionHash": "0x1111111111111111111111111111111111111111111111111111111111111111",
                "blockNumber": "0x4592000"
            }
        ]),
        "eth_sendRawTransaction" => {
            let raw_hex = params.get(0).and_then(|v| v.as_str()).unwrap_or("0x");
            let bytes = hex::decode(raw_hex.trim_start_matches("0x")).unwrap_or_default();
            json!(format!("0x{}", hex::encode(Keccak256::digest(&bytes))))
        }
        _ => json!("0x0"),
    };

    (
        StatusCode::OK,
        Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
    )
        .into_response()
}

#[tokio::test]
async fn pool_alloy_transport_fails_over_on_http_429_routes_logs_by_capability_and_handles_already_known(
) {
    // RPC 1: always 429 (simulates exhausted primary)
    let (url_429, calls_429, _h1) = start_mock_rpc(true, false, false).await;
    // RPC 2: healthy for eth_call/reads, but omits EthGetLogs (like mainnet.base.org)
    let (url_no_logs, calls_no_logs, _h2) = start_mock_rpc(false, true, false).await;
    // RPC 3: full capability healthy peer (like publicnode/drpc)
    let (url_full, calls_full, _h3) = start_mock_rpc(false, false, true).await;

    let cfg = RpcPoolConfig {
        request_timeout_ms: Some(5_000),
        endpoints: vec![
            RpcEndpoint {
                label: Some("dead-429".into()),
                priority: 0,
                ..RpcEndpoint::new(url_429)
            },
            RpcEndpoint {
                label: Some("no-logs".into()),
                priority: 1,
                capabilities: vec![
                    RpcCapability::EthChainId,
                    RpcCapability::EthBlockNumber,
                    RpcCapability::EthGetBalance,
                    RpcCapability::EthCall,
                ],
                ..RpcEndpoint::new(url_no_logs)
            },
            RpcEndpoint {
                label: Some("full-peer".into()),
                priority: 2,
                capabilities: vec![
                    RpcCapability::EthChainId,
                    RpcCapability::EthBlockNumber,
                    RpcCapability::EthGetBalance,
                    RpcCapability::EthCall,
                    RpcCapability::EthGetLogs,
                    RpcCapability::EthSendRawTransaction,
                ],
                ..RpcEndpoint::new(url_full)
            },
        ],
        ..Default::default()
    };

    let pool = build_async_pool(cfg);
    let cache = Arc::new(RpcReadCache::new());
    let transport = PoolAlloyTransport::with_pool(Arc::clone(&pool), Arc::clone(&cache));
    let provider = ProviderBuilder::new().on_client(RpcClient::new(transport, false));

    // 1. Alloy get_chain_id hits 429 on RPC 1 -> seamlessly fails over to RPC 2.
    let cid = provider.get_chain_id().await.expect("chain_id failover");
    assert_eq!(cid, 8453);
    assert_eq!(calls_429.load(Ordering::SeqCst), 1);
    assert_eq!(calls_no_logs.load(Ordering::SeqCst), 1);

    // 2. Repeated get_balance hits cache (zero extra upstream calls).
    let bal1 = provider
        .get_balance(Address::ZERO)
        .await
        .expect("balance 1");
    let before = calls_no_logs.load(Ordering::SeqCst);
    let bal2 = provider
        .get_balance(Address::ZERO)
        .await
        .expect("balance 2");
    assert_eq!(bal1, bal2);
    assert_eq!(
        calls_no_logs.load(Ordering::SeqCst),
        before,
        "balance should be cached"
    );

    // 3. eth_getLogs skips `no-logs` completely and goes directly to `full-peer`.
    let no_logs_before = calls_no_logs.load(Ordering::SeqCst);
    let logs = pool
        .call(
            "eth_getLogs",
            json!([{"address": "0x6aBE1d282f72B474E54527D93b979A4f64d3030a", "fromBlock": "0x1", "toBlock": "0x2"}]),
        )
        .await
        .expect("eth_getLogs via full-peer");
    assert_eq!(logs.as_array().unwrap().len(), 1);
    assert_eq!(
        calls_no_logs.load(Ordering::SeqCst),
        no_logs_before,
        "capability routing must never send eth_getLogs to no-logs endpoint"
    );
    assert!(calls_full.load(Ordering::SeqCst) >= 1);

    // 4. eth_sendRawTransaction receiving "already known" resolves to deterministic keccak256 hash.
    let raw_tx = vec![0x02u8, 0xf8, 0x01, 0x80];
    let expected_hash = format!("0x{}", hex::encode(Keccak256::digest(&raw_tx)));
    let pending = provider
        .send_raw_transaction(&raw_tx)
        .await
        .expect("already known must be treated as idempotent success");
    assert_eq!(format!("{:#x}", pending.tx_hash()), expected_hash);
}

#[tokio::test]
async fn local_rpc_proxy_serves_single_batch_cache_and_health() {
    let (url_429, _c1, _h1) = start_mock_rpc(true, false, false).await;
    let (url_ok, calls_ok, _h2) = start_mock_rpc(false, false, false).await;

    let pool = build_async_pool(RpcPoolConfig::from_urls([url_429, url_ok]));
    let cache = Arc::new(RpcReadCache::new());
    let app = build_proxy_router(RpcProxyState::with_pool(pool, cache));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let _proxy = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let http = reqwest::Client::new();
    let proxy_url = format!("http://{}/", addr);

    // Single call (fails over past 429 -> ok)
    let r1: Value = http
        .post(&proxy_url)
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "eth_chainId", "params": []}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r1["result"], "0x2105");
    assert_eq!(calls_ok.load(Ordering::SeqCst), 1);

    // Batch call: eth_chainId (cached!) + eth_blockNumber (1 new call)
    let batch: Value = http
        .post(&proxy_url)
        .json(&json!([
            {"jsonrpc": "2.0", "id": 10, "method": "eth_chainId", "params": []},
            {"jsonrpc": "2.0", "id": 11, "method": "eth_blockNumber", "params": []}
        ]))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let arr = batch.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["result"], "0x2105");
    assert_eq!(arr[1]["result"], "0x4592000");
    assert_eq!(
        calls_ok.load(Ordering::SeqCst),
        2,
        "cached eth_chainId in batch must not hit upstream"
    );

    // Health endpoint reports cache hits & healthy count
    let health: Value = http
        .get(format!("http://{}/health", addr))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
    assert!(health["cache"]["hits"].as_u64().unwrap() >= 1);
}

#[test]
fn default_free_pool_supports_all_eip1559_write_methods_and_routes_logs_safely() {
    let cfg = pistachio::rpc::config_default_with_override(None);
    assert!(cfg.endpoints.len() >= 10);

    let write_methods = [
        "eth_chainId",
        "eth_blockNumber",
        "eth_call",
        "eth_getBalance",
        "eth_gasPrice",
        "eth_feeHistory",
        "eth_maxPriorityFeePerGas",
        "eth_blobBaseFee",
        "eth_getBlockByNumber",
        "eth_estimateGas",
        "eth_getTransactionCount",
        "eth_sendRawTransaction",
        "eth_getTransactionReceipt",
        "eth_getTransactionByHash",
    ];
    for method in write_methods {
        let cap = RpcCapability::for_method(method);
        let supporting = cfg.endpoints.iter().filter(|e| e.supports(&cap)).count();
        assert_eq!(
            supporting,
            cfg.endpoints.len(),
            "all free endpoints must support {} for EIP-1559 reads/writes",
            method
        );
    }

    // `eth_getLogs` must exclude known log-throttling endpoints (e.g. mainnet.base.org)
    // while keeping >= 6 full-capability free endpoints available.
    let logs_cap = RpcCapability::EthGetLogs;
    let logs_supporting: Vec<&str> = cfg
        .endpoints
        .iter()
        .filter(|e| e.supports(&logs_cap))
        .map(|e| e.url.as_str())
        .collect();
    assert!(logs_supporting.len() >= 6);
    assert!(!logs_supporting.contains(&"https://mainnet.base.org"));
    assert!(logs_supporting.contains(&"https://base-rpc.publicnode.com"));
}

#[tokio::test]
async fn alloy_transport_and_proxy_preserve_evm_revert_and_failover_on_jsonrpc_rate_limit() {
    // Peer 1 returns HTTP 200 JSON-RPC -32005 rate limit envelope.
    let (url_rl, calls_rl, _h1) = start_mock_rpc_ex(false, false, false, true, false).await;
    // Peer 2 returns deterministic EVM revert on eth_call and healthy results on reads.
    let (url_rev, calls_rev, _h2) = start_mock_rpc_ex(false, false, true, false, true).await;
    // Peer 3 healthy backup (must NOT be hit on a deterministic EVM revert from peer 2).
    let (url_backup, calls_backup, _h3) = start_mock_rpc(false, false, false).await;

    // 1. JSON-RPC -32005 rate-limit envelope fails over cleanly in both Alloy & RpcProxy.
    let pool_rl = build_async_pool(RpcPoolConfig::from_urls([url_rl, url_backup.clone()]));
    let app = build_proxy_router(RpcProxyState::with_pool(
        Arc::clone(&pool_rl),
        Arc::new(RpcReadCache::new()),
    ));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy_addr = listener.local_addr().unwrap();
    let _proxy = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let http = reqwest::Client::new();
    let resp: Value = http
        .post(format!("http://{}/", proxy_addr))
        .json(&json!({"jsonrpc": "2.0", "id": 7, "method": "eth_blockNumber", "params": []}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(resp["result"], "0x4592000");
    assert!(calls_rl.load(Ordering::SeqCst) >= 1);
    assert_eq!(calls_backup.load(Ordering::SeqCst), 1);

    // 2. Deterministic EVM revert on eth_call preserves (code, message, data),
    //    does NOT retry peer 3, and does NOT trigger global rpc_rate_limit alert.
    pistachio::alerts::clear("rpc_rate_limit");
    let backup_before = calls_backup.load(Ordering::SeqCst);
    let pool_rev = build_async_pool(RpcPoolConfig::from_urls([url_rev, url_backup]));
    let transport =
        PoolAlloyTransport::with_pool(Arc::clone(&pool_rev), Arc::new(RpcReadCache::new()));
    let provider = ProviderBuilder::new().on_client(RpcClient::new(transport, false));

    let tx = alloy::rpc::types::TransactionRequest::default()
        .to(Address::ZERO)
        .input(alloy::primitives::Bytes::from_static(&[0x12, 0x34, 0x56, 0x78]).into());
    let err = provider
        .call(&tx)
        .await
        .expect_err("reverting eth_call must surface revert error");
    let err_str = err.to_string();
    assert!(
        err_str.contains("execution reverted") && err_str.contains("0x63e209ea"),
        "expected preserved EVM revert data, got: {}",
        err_str
    );
    assert_eq!(calls_rev.load(Ordering::SeqCst), 1);
    assert_eq!(
        calls_backup.load(Ordering::SeqCst),
        backup_before,
        "deterministic EVM revert must not spill to backup peer"
    );
    assert!(
        !pistachio::alerts::active()
            .iter()
            .any(|a| a.id == "rpc_rate_limit"),
        "deterministic EVM revert must not fire global rpc_rate_limit alert"
    );
}

/// Live read-only smoke test against Base mainnet using ONLY Pistachio's
/// zero-cost free RPC fleet (zero API keys, zero wallet writes).
/// Run explicitly with:
///   `cargo test --test rpc_pool_and_proxy_e2e live_base_mainnet_zero_cost_marketplace_and_balances -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn live_base_mainnet_zero_cost_marketplace_and_balances() {
    std::env::remove_var("BASE_RPC_URLS");
    let start = std::time::Instant::now();

    let contracts =
        pistachio::contracts::ContractClient::new(pistachio::rpc::DEFAULT_RPC_ENDPOINTS[0])
            .await
            .expect("ContractClient::new on free pool");

    // 1. Load entire Morpheus Base mainnet marketplace via Multicall3 on free RPCs.
    let cache = pistachio::marketplace::MarketplaceCache::new("");
    cache
        .load_from_rpc(&contracts)
        .await
        .expect("Multicall3 marketplace load on free Base RPCs");
    let data = cache.get().await;
    let mp_ms = start.elapsed().as_millis();
    println!(
        "LIVE FREE RPC MARKETPLACE: {} providers, {} bids in {}ms",
        data.provider_count, data.total_bids, mp_ms
    );
    assert!(
        data.provider_count > 0,
        "expected active Base mainnet providers"
    );
    assert!(data.total_bids > 0, "expected active Base mainnet bids");

    // 2. Atomic 1-call Multicall3 balance read + cache verification.
    let sample_addr = &data.providers[0].address;
    let b1 = contracts
        .get_wallet_balances_atomic(sample_addr)
        .await
        .expect("atomic wallet balances");
    let before_hits = pistachio::rpc::shared_read_cache().stats().hits;
    let b2 = contracts
        .get_wallet_balances_atomic(sample_addr)
        .await
        .expect("cached atomic wallet balances");
    let after_hits = pistachio::rpc::shared_read_cache().stats().hits;
    assert_eq!(b1.mor_wei, b2.mor_wei);
    assert!(
        after_hits > before_hits,
        "second atomic balance read must hit RpcReadCache"
    );

    // 3. Read-only provider status inspection on a real registered provider.
    let prov_status =
        pistachio::provider_node::onchain::fetch_provider_status(&contracts, sample_addr)
            .await
            .expect("fetch_provider_status");
    assert!(prov_status.registered);

    // 4. Verify EIP-1559 write-prep RPC methods work on the default zero-cost pool!
    let shared = pistachio::rpc::shared_pool();
    let fee_hist = shared
        .call("eth_feeHistory", json!(["0x4", "latest", [20]]))
        .await
        .expect("eth_feeHistory on free pool");
    assert!(fee_hist.get("baseFeePerGas").is_some());
    let prio = shared
        .call("eth_maxPriorityFeePerGas", json!([]))
        .await
        .expect("eth_maxPriorityFeePerGas on free pool");
    assert!(prio.as_str().unwrap_or("").starts_with("0x"));
    let blk = shared
        .call("eth_getBlockByNumber", json!(["latest", false]))
        .await
        .expect("eth_getBlockByNumber on free pool");
    assert!(blk.get("number").is_some());

    println!(
        "LIVE PROVIDER STATUS: {} endpoint={} stake={:.2} MOR bids={}",
        prov_status.address,
        prov_status.endpoint,
        prov_status.stake_mor,
        prov_status.active_bids.len()
    );
    println!(
        "RPC CACHE STATS: {:?}",
        pistachio::rpc::shared_read_cache().stats()
    );
    println!("RPC LOG STATS: {:?}", pistachio::rpc_log::endpoint_stats());
}
