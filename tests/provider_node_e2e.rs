//! End-to-end integration tests for Pistachio's Morpheus Provider Node
//! (`pistachio::provider_node`) proxying MOR-RPC TCP sessions to an
//! OpenAI-compatible HTTP upstream.
//!
//! Runs completely offline with zero MOR, zero ETH, and zero external network
//! calls while exercising real TCP framing, Go-compatible secp256k1 ECDSA
//! signing/verification, go-ethereum ECIES encryption/decryption, SSE
//! streaming, cold-start ECDSA pubkey recovery, capacity gating, and
//! Base Diamond ABI approval/report generation.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use pistachio::morrpc::{MorRpc, RpcMessage, TcpContext};
use pistachio::provider::ProviderClient;
use pistachio::provider_node::config::{
    ProviderModelRoute, ProviderNodeConfig, UpstreamConfig, DEFAULT_CHAIN_ID,
};
use pistachio::provider_node::protocol::eth_signed_message_hash;
use pistachio::provider_node::start_provider_node;
use serde_json::{json, Value};
use tokio::net::TcpListener;

#[derive(Clone)]
struct MockOpenAiState {
    expected_bearer: String,
    expected_title: String,
    delay: Duration,
    force_error_status: Arc<AtomicUsize>,
    received_models: Arc<tokio::sync::Mutex<Vec<String>>>,
}

async fn start_mock_openai(
    delay: Duration,
) -> (String, MockOpenAiState, tokio::task::JoinHandle<()>) {
    let state = MockOpenAiState {
        expected_bearer: "Bearer test-upstream-key-123".to_string(),
        expected_title: "PistachioTestNode".to_string(),
        delay,
        force_error_status: Arc::new(AtomicUsize::new(0)),
        received_models: Arc::new(tokio::sync::Mutex::new(Vec::new())),
    };

    let app = Router::new()
        .route("/v1/models", get(|| async { Json(json!({ "data": [] })) }))
        .route("/v1/chat/completions", post(handle_mock_completions))
        .with_state(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{}/v1", addr), state, handle)
}

async fn handle_mock_completions(
    State(st): State<MockOpenAiState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    // Verify Bearer auth & custom header propagation.
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if auth != st.expected_bearer {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing or wrong authorization header" })),
        )
            .into_response();
    }
    let title = headers
        .get("x-title")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if title != st.expected_title {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing X-Title header" })),
        )
            .into_response();
    }

    let forced = st.force_error_status.load(Ordering::SeqCst);
    if forced != 0 {
        let code = StatusCode::from_u16(forced as u16).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        return (code, Json(json!({ "error": "upstream simulated failure" }))).into_response();
    }

    let model = body
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    st.received_models.lock().await.push(model.clone());

    let user_text = body
        .get("messages")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if !st.delay.is_zero() {
        tokio::time::sleep(st.delay).await;
    }

    let is_stream = body
        .get("stream")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if is_stream {
        let c1 = json!({
            "id": "chatcmpl-stream-1",
            "object": "chat.completion.chunk",
            "model": model,
            "choices": [{ "index": 0, "delta": { "content": "Hello " }, "finish_reason": null }]
        });
        let c2 = json!({
            "id": "chatcmpl-stream-1",
            "object": "chat.completion.chunk",
            "model": model,
            "choices": [{ "index": 0, "delta": { "content": format!("from {} ({})", model, user_text) }, "finish_reason": null }]
        });
        let c3 = json!({
            "id": "chatcmpl-stream-1",
            "object": "chat.completion.chunk",
            "model": model,
            "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": 11, "completion_tokens": 7, "total_tokens": 18 }
        });
        let sse = format!(
            "data: {}\n\ndata: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
            c1, c2, c3
        );
        (StatusCode::OK, [("content-type", "text/event-stream")], sse).into_response()
    } else {
        (
            StatusCode::OK,
            Json(json!({
                "id": "chatcmpl-sync-1",
                "object": "chat.completion",
                "model": model,
                "choices": [{
                    "index": 0,
                    "message": {
                        "role": "assistant",
                        "content": format!("Sync reply via {}: {}", model, user_text)
                    },
                    "finish_reason": "stop"
                }],
                "usage": { "prompt_tokens": 10, "completion_tokens": 9, "total_tokens": 19 }
            })),
        )
            .into_response()
    }
}

fn build_provider_config(
    upstream_base_url: String,
    provider_pk: String,
    bid_id: &str,
    max_concurrent: usize,
    with_health: bool,
) -> ProviderNodeConfig {
    let mut extra_headers = HashMap::new();
    extra_headers.insert("X-Title".to_string(), "PistachioTestNode".to_string());
    ProviderNodeConfig {
        listen: "127.0.0.1:0".to_string(),
        health_listen: with_health.then(|| "127.0.0.1:0".to_string()),
        public_endpoint: "127.0.0.1:3333".to_string(),
        private_key: Some(provider_pk),
        chain_id: DEFAULT_CHAIN_ID,
        max_concurrent,
        verify_on_chain: false,
        timestamp_skew_secs: 300,
        rpc_url: None,
        upstream: UpstreamConfig {
            base_url: upstream_base_url,
            api_key: Some("test-upstream-key-123".to_string()),
            extra_headers,
            timeout_secs: 30,
        },
        models: vec![ProviderModelRoute {
            bid_id: bid_id.to_string(),
            morpheus_model: "llama-3.3-70b".to_string(),
            upstream_model: "gpt-4o-mini-proxied".to_string(),
            price_mor_per_day: Some(0.5),
        }],
    }
}

const PROVIDER_PK: &str = "0x1111111111111111111111111111111111111111111111111111111111111111";
const CLIENT_PK: &str = "0x2222222222222222222222222222222222222222222222222222222222222222";
const TEST_BID_ID: &str = "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const TEST_SESSION_ID: &str = "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

#[tokio::test]
async fn provider_node_full_lifecycle_streaming_buffered_report_and_health() {
    let (upstream_url, upstream_state, _up_handle) = start_mock_openai(Duration::ZERO).await;
    let cfg = build_provider_config(upstream_url, PROVIDER_PK.to_string(), TEST_BID_ID, 8, true);
    let node = start_provider_node(cfg).await.expect("start provider node");
    assert!(
        node.state.config.private_key.is_none(),
        "private key must be scrubbed from ProviderState.config after startup"
    );
    assert!(
        node.state.config.upstream.api_key.is_none(),
        "upstream API key must be scrubbed from ProviderState.config after startup"
    );
    let tcp_url = format!("http://{}", node.tcp_addr);
    let health_addr = node.health_addr.expect("health listener enabled");

    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();
    let provider_client = ProviderClient::new(CLIENT_PK, "").await.unwrap();
    provider_client
        .set_endpoint(&node.provider_address, &node.tcp_addr.to_string())
        .await;

    // 1. network.ping
    let ping_msg = RpcMessage {
        id: "ping-1".to_string(),
        method: "network.ping".to_string(),
        params_json: "{}".to_string(),
    };
    let ping_resp = client_rpc.send(&tcp_url, &ping_msg).await.expect("ping");
    assert!(ping_resp.error.is_none());
    let ping_result = ping_resp.result.expect("ping result");
    assert_eq!(
        ping_result["provider"].as_str().unwrap(),
        node.provider_address
    );

    // 2. session.request (full signature & Base Diamond approval ABI verification)
    let (prov_addr, approval, approval_sig) = client_rpc
        .initiate_session(&tcp_url, TEST_BID_ID, "1000000000000000000")
        .await
        .expect("initiate_session");
    assert_eq!(prov_addr, node.provider_address);
    assert_eq!(
        approval.len(),
        128,
        "Base Diamond approval must be 128 bytes"
    );
    assert_eq!(approval_sig.len(), 65, "ECDSA signature must be 65 bytes");
    assert!(
        approval_sig[64] == 27 || approval_sig[64] == 28,
        "Solidity ecrecover requires v in {{27, 28}}, got {}",
        approval_sig[64]
    );
    // Verify Base Diamond EIP-191(keccak256(approval)) signature AND millisecond timestamp.
    let approval_eth_hash = eth_signed_message_hash(&approval);
    let recovered_approval_signer =
        MorRpc::recover_signer(&approval_eth_hash, &approval_sig).expect("recover approval");
    assert_eq!(
        recovered_approval_signer, node.provider_address,
        "openSession approval MUST be signed over EIP-191(keccak256(approval))"
    );
    let approval_ts = u64::from_be_bytes(approval[120..128].try_into().unwrap());
    assert!(
        approval_ts > 1_000_000_000_000,
        "openSession approval timestamp must be Unix milliseconds, got {}",
        approval_ts
    );

    // 3. session.prompt (non-streaming buffered + ECIES round-trip + model rewrite)
    let sync_req = json!({
        "model": "llama-3.3-70b",
        "stream": false,
        "messages": [{ "role": "user", "content": "ping sync" }]
    });
    let sync_resp = provider_client
        .initiate_and_prompt(
            &node.provider_address,
            &client_rpc.address(),
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &sync_req,
        )
        .await
        .expect("buffered prompt");
    let content = sync_resp["choices"][0]["message"]["content"]
        .as_str()
        .expect("reply content");
    assert!(
        content.contains("Sync reply via gpt-4o-mini-proxied: ping sync"),
        "unexpected reply: {}",
        content
    );

    // 4. session.prompt (streaming SSE over TCP with per-chunk ECIES encryption)
    let stream_req = json!({
        "model": "llama-3.3-70b",
        "stream": true,
        "messages": [{ "role": "user", "content": "ping stream" }]
    });
    let mut rx = provider_client
        .initiate_and_prompt_streaming(
            &node.provider_address,
            &client_rpc.address(),
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &stream_req,
        )
        .await
        .expect("streaming prompt");

    let mut streamed = String::new();
    let mut saw_usage = false;
    while let Some(chunk_res) = rx.recv().await {
        let chunk = chunk_res.expect("valid decrypted stream chunk");
        if let Some(delta) = chunk["choices"][0]["delta"]["content"].as_str() {
            streamed.push_str(delta);
        }
        if chunk.get("usage").is_some() {
            saw_usage = true;
        }
    }
    assert_eq!(streamed, "Hello from gpt-4o-mini-proxied (ping stream)");
    assert!(saw_usage, "usage chunk must survive SSE -> ECIES proxy");

    // Verify upstream received the rewritten model ID for both calls.
    let models = upstream_state.received_models.lock().await;
    assert_eq!(
        models.as_slice(),
        &["gpt-4o-mini-proxied", "gpt-4o-mini-proxied"]
    );
    drop(models);

    // 5. session.report (224-byte Base Diamond close receipt + valid provider signature)
    let (report_receipt, report_sig) = provider_client
        .request_provider_report(&tcp_url, TEST_SESSION_ID)
        .await
        .expect("session.report");
    assert_eq!(
        report_receipt.len(),
        224,
        "closeout receipt must be 224 bytes"
    );
    assert_eq!(report_sig.len(), 65);
    assert!(report_sig[64] == 27 || report_sig[64] == 28);
    let receipt_eth_hash = eth_signed_message_hash(&report_receipt);
    let recovered =
        MorRpc::recover_signer(&receipt_eth_hash, &report_sig).expect("recover EIP-191 report");
    assert_eq!(
        recovered, node.provider_address,
        "closeSession receipt MUST be signed over EIP-191(keccak256(receipt))"
    );
    let report_ts = u64::from_be_bytes(report_receipt[88..96].try_into().unwrap());
    assert!(
        report_ts > 1_000_000_000_000,
        "closeSession receipt timestamp must be Unix milliseconds, got {}",
        report_ts
    );

    // 6. HTTP /health and /status telemetry
    let http = reqwest::Client::new();
    let health: Value = http
        .get(format!("http://{}/health", health_addr))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["provider"], node.provider_address);

    let status: Value = http
        .get(format!("http://{}/status", health_addr))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status["active_streams"], 0);
    assert!(status["total_prompts"].as_u64().unwrap() >= 2);
    assert!(status["total_reports"].as_u64().unwrap() >= 1);

    node.shutdown().await;
}

#[tokio::test]
async fn provider_node_cold_restart_recovers_client_pubkey_from_prompt_signature() {
    let (upstream_url, _st, _up_handle) = start_mock_openai(Duration::ZERO).await;
    let cfg = build_provider_config(upstream_url, PROVIDER_PK.to_string(), TEST_BID_ID, 4, false);
    let node = start_provider_node(cfg).await.expect("start provider");
    let tcp_url = format!("http://{}", node.tcp_addr);

    // Client sends session.prompt WITHOUT ever calling session.request on this
    // freshly restarted node. Provider must recover the client's 65-byte pubkey
    // from the ECDSA signature and ECIES-encrypt the reply.
    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();
    let prompt_json = json!({
        "model": "llama-3.3-70b",
        "stream": false,
        "messages": [{ "role": "user", "content": "cold restart test" }]
    });
    let prompt_msg = client_rpc
        .session_prompt_request(TEST_SESSION_ID, &prompt_json, "cold-1")
        .unwrap();
    let resp = client_rpc
        .send_with_context(&tcp_url, &prompt_msg, &TcpContext::default())
        .await
        .expect("cold prompt send");
    assert!(resp.error.is_none(), "unexpected error: {:?}", resp.error);

    let encrypted_hex = resp.result.unwrap()["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        encrypted_hex.starts_with("04"),
        "response must be ECIES-encrypted"
    );
    let decrypted = client_rpc
        .decrypt(&encrypted_hex)
        .expect("decrypt with client key");
    let completion: Value = serde_json::from_slice(&decrypted).unwrap();
    assert!(completion["choices"][0]["message"]["content"]
        .as_str()
        .unwrap()
        .contains("cold restart test"));

    node.shutdown().await;
}

#[tokio::test]
async fn provider_node_rejects_forged_signature_enforces_capacity_and_surfaces_upstream_errors() {
    let (upstream_url, upstream_state, _up_handle) =
        start_mock_openai(Duration::from_millis(250)).await;
    let cfg = build_provider_config(
        upstream_url,
        PROVIDER_PK.to_string(),
        TEST_BID_ID,
        1, // max_concurrent = 1 so second overlapping prompt triggers "no capacity"
        false,
    );
    let node = start_provider_node(cfg).await.expect("start provider");
    let tcp_url = format!("http://{}", node.tcp_addr);

    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();

    // 1. Forged signature (signed by client key, claiming a different user address)
    let forged = client_rpc
        .session_request_full(
            "0x000000000000000000000000000000000000dead",
            "1000",
            TEST_BID_ID,
            "forged-1",
        )
        .unwrap();
    let forged_err = client_rpc
        .send(&tcp_url, &forged)
        .await
        .expect_err("forged user signature must be rejected");
    assert!(
        forged_err.to_string().contains("authenticate signature"),
        "expected signature error, got: {}",
        forged_err
    );

    // 2. Capacity gate: fire 2 concurrent prompts with max_concurrent = 1.
    let prompt_body = json!({
        "model": "llama-3.3-70b",
        "stream": false,
        "messages": [{ "role": "user", "content": "slow" }]
    });
    let msg1 = client_rpc
        .session_prompt_request(TEST_SESSION_ID, &prompt_body, "cap-1")
        .unwrap();
    let msg2 = client_rpc
        .session_prompt_request(TEST_SESSION_ID, &prompt_body, "cap-2")
        .unwrap();

    let c1 = MorRpc::new(CLIENT_PK).unwrap();
    let c2 = MorRpc::new(CLIENT_PK).unwrap();
    let u1 = tcp_url.clone();
    let u2 = tcp_url.clone();
    let (r1, r2) = tokio::join!(async move { c1.send(&u1, &msg1).await }, async move {
        tokio::time::sleep(Duration::from_millis(30)).await;
        c2.send(&u2, &msg2).await
    });
    assert!(r1.is_ok(), "first prompt should succeed: {:?}", r1);
    let err2 = r2.expect_err("second concurrent prompt must hit capacity gate");
    assert!(
        err2.to_string().to_ascii_lowercase().contains("capacity"),
        "expected capacity error, got: {}",
        err2
    );

    // 3. Upstream HTTP 429 error propagates cleanly as JSON-RPC error (no hang).
    upstream_state
        .force_error_status
        .store(429, Ordering::SeqCst);
    let msg3 = client_rpc
        .session_prompt_request(TEST_SESSION_ID, &prompt_body, "err-429")
        .unwrap();
    let err3 = client_rpc
        .send(&tcp_url, &msg3)
        .await
        .expect_err("upstream 429 must return JSON-RPC error");
    assert!(
        err3.to_string().contains("429"),
        "expected 429 error, got: {}",
        err3
    );

    node.shutdown().await;
}

#[tokio::test]
async fn provider_node_streaming_preserves_multibyte_utf8_split_across_chunks() {
    use axum::body::Body;
    use futures::stream;

    // Build an SSE payload containing 4-byte emoji, 3-byte CJK, and 3-byte em-dash
    // and split it into 2-byte HTTP chunks so every multi-byte UTF-8 character
    // is cut right across chunk boundaries (and omit trailing \n on final line).
    let expected_text = "Hello 🚀 你好 — café!";
    let chunk_json = json!({
        "id": "chatcmpl-utf8",
        "object": "chat.completion.chunk",
        "model": "gpt-4o-mini-proxied",
        "choices": [{ "index": 0, "delta": { "content": expected_text }, "finish_reason": "stop" }]
    });
    let sse_bytes = format!("data: {}", chunk_json).into_bytes();

    let app = Router::new().route(
        "/v1/chat/completions",
        post(move || {
            let bytes = sse_bytes.clone();
            async move {
                let pieces: Vec<std::result::Result<Vec<u8>, std::io::Error>> =
                    bytes.chunks(2).map(|c| Ok(c.to_vec())).collect();
                (
                    StatusCode::OK,
                    [("content-type", "text/event-stream")],
                    Body::from_stream(stream::iter(pieces)),
                )
            }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let _up = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let cfg = build_provider_config(
        format!("http://{}/v1", addr),
        PROVIDER_PK.to_string(),
        TEST_BID_ID,
        4,
        false,
    );
    let node = start_provider_node(cfg).await.expect("start provider");
    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();
    let provider_client = ProviderClient::new(CLIENT_PK, "").await.unwrap();
    provider_client
        .set_endpoint(&node.provider_address, &node.tcp_addr.to_string())
        .await;

    let req = json!({
        "model": "llama-3.3-70b",
        "stream": true,
        "messages": [{ "role": "user", "content": "utf8 test" }]
    });
    let mut rx = provider_client
        .initiate_and_prompt_streaming(
            &node.provider_address,
            &client_rpc.address(),
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &req,
        )
        .await
        .expect("utf8 stream");

    let mut out = String::new();
    while let Some(item) = rx.recv().await {
        let chunk = item.expect("decrypt utf8 chunk");
        if let Some(s) = chunk["choices"][0]["delta"]["content"].as_str() {
            out.push_str(s);
        }
    }
    assert_eq!(out, expected_text, "multi-byte UTF-8 must not be corrupted");
    node.shutdown().await;
}

/// ABI-encode a `getSession(bytes32)` return buffer matching `decode_raw_session_tuple`.
fn encode_mock_get_session(
    user_hex: &str,
    bid_id_hex: &str,
    opened_at: u64,
    ends_at: u64,
    closed_at: u64,
) -> String {
    use alloy::primitives::{Address, U256};
    use std::str::FromStr;

    let user = Address::from_str(user_hex).unwrap();
    let bid = hex::decode(bid_id_hex.trim_start_matches("0x")).unwrap();
    let mut buf = vec![0u8; 320];
    // word 0: tuple offset = 32
    buf[31] = 32;
    // word 1 (32..64): user address right-aligned in [44..64]
    buf[44..64].copy_from_slice(user.as_slice());
    // word 2 (64..96): bid_id
    buf[64..96].copy_from_slice(&bid[..32]);
    // word 3 (96..128): stake = 1 MOR
    buf[96..128].copy_from_slice(&U256::from(1_000_000_000_000_000_000u128).to_be_bytes::<32>());
    // word 7 (224..256): openedAt
    buf[224..256].copy_from_slice(&U256::from(opened_at).to_be_bytes::<32>());
    // word 8 (256..288): endsAt
    buf[256..288].copy_from_slice(&U256::from(ends_at).to_be_bytes::<32>());
    // word 9 (288..320): closedAt
    buf[288..320].copy_from_slice(&U256::from(closed_at).to_be_bytes::<32>());
    format!("0x{}", hex::encode(buf))
}

/// ABI-encode a `getBid(bytes32)` return buffer matching `IMarketplace::Bid`.
fn encode_mock_get_bid(provider_hex: &str, model_id_hex: &str, price: u64) -> String {
    use alloy::primitives::{Address, U256};
    use std::str::FromStr;

    let provider = Address::from_str(provider_hex).unwrap();
    let model = hex::decode(model_id_hex.trim_start_matches("0x")).unwrap();
    let mut buf = vec![0u8; 192]; // 6 * 32 bytes (fixed tuple, no offset word)
    buf[12..32].copy_from_slice(provider.as_slice());
    buf[32..64].copy_from_slice(&model[..32]);
    buf[64..96].copy_from_slice(&U256::from(price).to_be_bytes::<32>());
    format!("0x{}", hex::encode(buf))
}

#[tokio::test]
async fn provider_node_on_chain_session_verification_enforces_owner_provider_closed_and_expiry() {
    use alloy::primitives::keccak256;

    let provider_addr = MorRpc::new(PROVIDER_PK).unwrap().address();
    let client_addr = MorRpc::new(CLIENT_PK).unwrap().address();
    let other_addr = "0x000000000000000000000000000000000000dead";
    let model_hex = "0xcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let sid_valid = "0x1000000000000000000000000000000000000000000000000000000000000001";
    let sid_wrong_prov = "0x2000000000000000000000000000000000000000000000000000000000000002";
    let sid_wrong_user = "0x3000000000000000000000000000000000000000000000000000000000000003";
    let sid_closed = "0x4000000000000000000000000000000000000000000000000000000000000004";
    let sid_expired = "0x5000000000000000000000000000000000000000000000000000000000000005";

    let bid_ours = TEST_BID_ID;
    let bid_other = "0x9999999999999999999999999999999999999999999999999999999999999999";

    let mut sessions_map: HashMap<String, String> = HashMap::new();
    sessions_map.insert(
        sid_valid.to_string(),
        encode_mock_get_session(&client_addr, bid_ours, now_secs - 60, now_secs + 3600, 0),
    );
    sessions_map.insert(
        sid_wrong_prov.to_string(),
        encode_mock_get_session(&client_addr, bid_other, now_secs - 60, now_secs + 3600, 0),
    );
    sessions_map.insert(
        sid_wrong_user.to_string(),
        encode_mock_get_session(other_addr, bid_ours, now_secs - 60, now_secs + 3600, 0),
    );
    sessions_map.insert(
        sid_closed.to_string(),
        encode_mock_get_session(
            &client_addr,
            bid_ours,
            now_secs - 600,
            now_secs + 3600,
            now_secs - 10,
        ),
    );
    sessions_map.insert(
        sid_expired.to_string(),
        encode_mock_get_session(&client_addr, bid_ours, now_secs - 600, now_secs - 10, 0),
    );

    let mut bids_map: HashMap<String, String> = HashMap::new();
    bids_map.insert(
        bid_ours.to_string(),
        encode_mock_get_bid(&provider_addr, model_hex, 1000),
    );
    bids_map.insert(
        bid_other.to_string(),
        encode_mock_get_bid(other_addr, model_hex, 1000),
    );

    let sel_get_session = hex::encode(&keccak256("getSession(bytes32)".as_bytes())[..4]);
    let sel_get_bid = hex::encode(&keccak256("getBid(bytes32)".as_bytes())[..4]);

    let mock_rpc_app = Router::new().route(
        "/",
        post(move |Json(body): Json<Value>| {
            let sessions_map = sessions_map.clone();
            let bids_map = bids_map.clone();
            let sel_get_session = sel_get_session.clone();
            let sel_get_bid = sel_get_bid.clone();
            async move {
                let id = body.get("id").cloned().unwrap_or(json!(1));
                let method = body.get("method").and_then(|v| v.as_str()).unwrap_or("");
                if method == "eth_chainId" {
                    return Json(json!({"jsonrpc":"2.0","id":id,"result":"0x2105"}));
                }
                if method == "eth_call" {
                    let data = body["params"][0]["data"]
                        .as_str()
                        .unwrap_or("")
                        .trim_start_matches("0x")
                        .to_ascii_lowercase();
                    if data.len() >= 72 {
                        let sel = &data[..8];
                        let arg = format!("0x{}", &data[8..72]);
                        if sel == sel_get_session {
                            if let Some(res) = sessions_map.get(&arg) {
                                return Json(json!({"jsonrpc":"2.0","id":id,"result":res}));
                            }
                        } else if sel == sel_get_bid {
                            if let Some(res) = bids_map.get(&arg) {
                                return Json(json!({"jsonrpc":"2.0","id":id,"result":res}));
                            }
                        }
                    }
                }
                Json(json!({
                    "jsonrpc":"2.0",
                    "id":id,
                    "error":{"code":3,"message":"execution reverted"}
                }))
            }
        }),
    );

    let rpc_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let rpc_url = format!("http://{}", rpc_listener.local_addr().unwrap());
    let _rpc_handle = tokio::spawn(async move {
        let _ = axum::serve(rpc_listener, mock_rpc_app).await;
    });

    let (upstream_url, _st, _up_handle) = start_mock_openai(Duration::ZERO).await;
    let mut cfg =
        build_provider_config(upstream_url, PROVIDER_PK.to_string(), TEST_BID_ID, 4, false);
    cfg.verify_on_chain = true;
    cfg.rpc_url = Some(rpc_url);

    let node = start_provider_node(cfg)
        .await
        .expect("start verified provider");
    let tcp_url = format!("http://{}", node.tcp_addr);
    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();
    let provider_client = ProviderClient::new(CLIENT_PK, "").await.unwrap();
    provider_client
        .set_endpoint(&node.provider_address, &node.tcp_addr.to_string())
        .await;

    let prompt = json!({
        "model": "llama-3.3-70b",
        "stream": false,
        "messages": [{ "role": "user", "content": "verified" }]
    });

    // 1. Valid active session -> succeeds!
    let msg_ok = client_rpc
        .session_prompt_request(sid_valid, &prompt, "v-ok")
        .unwrap();
    let ok_resp = client_rpc
        .send(&tcp_url, &msg_ok)
        .await
        .expect("valid on-chain session must succeed");
    assert!(ok_resp.error.is_none());

    // 2. Wrong provider -> rejected!
    let msg_wp = client_rpc
        .session_prompt_request(sid_wrong_prov, &prompt, "v-wp")
        .unwrap();
    let err_wp = client_rpc
        .send(&tcp_url, &msg_wp)
        .await
        .expect_err("wrong provider must be rejected");
    assert!(
        err_wp.to_string().contains("Session belongs to provider"),
        "{err_wp}"
    );

    // 3. Wrong user -> rejected!
    let msg_wu = client_rpc
        .session_prompt_request(sid_wrong_user, &prompt, "v-wu")
        .unwrap();
    let err_wu = client_rpc
        .send(&tcp_url, &msg_wu)
        .await
        .expect_err("wrong user must be rejected");
    assert!(
        err_wu.to_string().contains("Session user does not match"),
        "{err_wu}"
    );

    // 4. Closed session -> rejected!
    let msg_cl = client_rpc
        .session_prompt_request(sid_closed, &prompt, "v-cl")
        .unwrap();
    let err_cl = client_rpc
        .send(&tcp_url, &msg_cl)
        .await
        .expect_err("closed session must be rejected");
    assert!(err_cl.to_string().contains("closed"), "{err_cl}");

    // 5. Expired session -> rejected on session.prompt, ALLOWED on session.report!
    let msg_ex = client_rpc
        .session_prompt_request(sid_expired, &prompt, "v-ex")
        .unwrap();
    let err_ex = client_rpc
        .send(&tcp_url, &msg_ex)
        .await
        .expect_err("expired session prompt must be rejected");
    assert!(err_ex.to_string().contains("expired"), "{err_ex}");

    let (rep, sig) = provider_client
        .request_provider_report(&tcp_url, sid_expired)
        .await
        .expect("expired session MUST still be allowed to request session.report");
    assert_eq!(rep.len(), 224);
    assert_eq!(
        MorRpc::recover_signer(&eth_signed_message_hash(&rep), &sig).unwrap(),
        node.provider_address
    );

    node.shutdown().await;
}

/// Verifies OpenRouter-specific upstream proxy behavior end-to-end:
/// - Forwards `Authorization: Bearer ...`, `HTTP-Referer`, and `X-Title` headers
/// - Rewrites Morpheus model (`deepseek-v4-flash`) to OpenRouter slug (`deepseek/deepseek-chat-v3-0324`)
/// - Cleanly ignores OpenRouter `: OPENROUTER PROCESSING` SSE keep-alive comments
/// - Encrypts every token-live chunk over ECIES back to the Pistachio consumer
#[tokio::test]
async fn provider_node_openrouter_proxy_e2e() {
    use axum::http::HeaderMap;
    use std::collections::HashMap;
    use tokio::sync::Mutex;

    let captured_headers: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let captured_model: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let h_clone = captured_headers.clone();
    let m_clone = captured_model.clone();

    let openrouter_mock = Router::new().route(
        "/api/v1/chat/completions",
        post(move |headers: HeaderMap, Json(body): Json<Value>| {
            let h_clone = h_clone.clone();
            let m_clone = m_clone.clone();
            async move {
                let mut seen = h_clone.lock().await;
                for key in ["authorization", "http-referer", "x-title"] {
                    if let Some(v) = headers.get(key).and_then(|v| v.to_str().ok()) {
                        seen.push((key.to_string(), v.to_string()));
                    }
                }
                drop(seen);
                *m_clone.lock().await = body["model"].as_str().unwrap_or_default().to_string();

                let sse = concat!(
                    ": OPENROUTER PROCESSING\n\n",
                    ": OPENROUTER PROCESSING\n\n",
                    "data: {\"id\":\"or-1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hello from \"}}]}\n\n",
                    "data: {\"id\":\"or-1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"OpenRouter!\"}}],\"usage\":{\"prompt_tokens\":14,\"completion_tokens\":6}}\n\n",
                    "data: [DONE]\n\n"
                );
                axum::response::Response::builder()
                    .status(StatusCode::OK)
                    .header("content-type", "text/event-stream")
                    .body(axum::body::Body::from(sse))
                    .unwrap()
            }
        }),
    );

    let or_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let or_url = format!("http://{}/api/v1", or_listener.local_addr().unwrap());
    let _or_handle = tokio::spawn(async move {
        let _ = axum::serve(or_listener, openrouter_mock).await;
    });

    let mut extra_headers = HashMap::new();
    extra_headers.insert(
        "HTTP-Referer".to_string(),
        "https://node.example.com".to_string(),
    );
    extra_headers.insert("X-Title".to_string(), "Pistachio Morpheus Node".to_string());

    let cfg = ProviderNodeConfig {
        listen: "127.0.0.1:0".to_string(),
        health_listen: None,
        public_endpoint: "127.0.0.1:0".to_string(),
        private_key: Some(PROVIDER_PK.to_string()),
        chain_id: 8453,
        max_concurrent: 4,
        verify_on_chain: false,
        timestamp_skew_secs: 300,
        rpc_url: None,
        upstream: UpstreamConfig {
            base_url: or_url,
            api_key: Some("test-openrouter-key-123".to_string()),
            extra_headers,
            timeout_secs: 30,
        },
        models: vec![ProviderModelRoute {
            bid_id: TEST_BID_ID.to_string(),
            morpheus_model: "deepseek-v4-flash".to_string(),
            upstream_model: "deepseek/deepseek-chat-v3-0324".to_string(),
            price_mor_per_day: Some(0.25),
        }],
    };

    let node = start_provider_node(cfg)
        .await
        .expect("start openrouter provider");
    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();
    let provider_client = ProviderClient::new(CLIENT_PK, "").await.unwrap();
    provider_client
        .set_endpoint(&node.provider_address, &node.tcp_addr.to_string())
        .await;

    let stream_req = json!({
        "model": "deepseek-v4-flash",
        "stream": true,
        "messages": [{ "role": "user", "content": "ping openrouter" }]
    });
    let mut rx = provider_client
        .initiate_and_prompt_streaming(
            &node.provider_address,
            &client_rpc.address(),
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &stream_req,
        )
        .await
        .expect("openrouter stream starts");

    let mut assembled = String::new();
    let mut saw_usage = false;
    while let Some(chunk_res) = rx.recv().await {
        let parsed = chunk_res.expect("valid decrypted OpenRouter chunk");
        if let Some(delta) = parsed["choices"][0]["delta"]["content"].as_str() {
            assembled.push_str(delta);
        }
        if parsed.get("usage").is_some() {
            saw_usage = true;
        }
    }

    assert_eq!(assembled, "Hello from OpenRouter!");
    assert!(saw_usage, "OpenRouter usage chunk must survive ECIES proxy");
    assert_eq!(
        captured_model.lock().await.as_str(),
        "deepseek/deepseek-chat-v3-0324"
    );
    let seen = captured_headers.lock().await.clone();
    assert!(seen.contains(&(
        "authorization".to_string(),
        "Bearer test-openrouter-key-123".to_string()
    )));
    assert!(seen.contains(&(
        "http-referer".to_string(),
        "https://node.example.com".to_string()
    )));
    assert!(seen.contains(&("x-title".to_string(), "Pistachio Morpheus Node".to_string())));

    node.shutdown().await;
}

/// Offline E2E test verifying multimodal image & video payloads survive
/// `pistachio provider` -> ECIES MOR-RPC TCP -> `ProviderClient` -> `ChatResponse`
/// deserialization without stripping `modalities`, `images`, or `videos`.
#[tokio::test]
async fn provider_node_multimodal_image_and_video_passthrough_e2e() {
    use std::collections::HashMap;
    use tokio::sync::Mutex;

    let captured_modalities: Arc<Mutex<Value>> = Arc::new(Mutex::new(Value::Null));
    let m_clone = captured_modalities.clone();

    let mm_mock = Router::new().route(
        "/api/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let m_clone = m_clone.clone();
            async move {
                *m_clone.lock().await = body.get("modalities").cloned().unwrap_or(Value::Null);
                let is_stream = body["stream"].as_bool().unwrap_or(false);
                if is_stream {
                    let sse = concat!(
                        ": OPENROUTER PROCESSING\n\n",
                        "data: {\"id\":\"mm-1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Here is your image.\"}}]}\n\n",
                        "data: {\"id\":\"mm-1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"images\":[{\"type\":\"image_url\",\"image_url\":{\"url\":\"data:image/png;base64,iVBORw0KGgo=\"}}],\"videos\":[{\"type\":\"video_url\",\"video_url\":{\"url\":\"data:video/mp4;base64,AAAAIGZ0eXA=\"}}]}}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":25}}\n\n",
                        "data: [DONE]\n\n"
                    );
                    axum::response::Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "text/event-stream")
                        .body(axum::body::Body::from(sse))
                        .unwrap()
                } else {
                    Json(json!({
                        "id": "mm-sync-1",
                        "object": "chat.completion",
                        "created": 1700000000u64,
                        "model": body["model"],
                        "choices": [{
                            "index": 0,
                            "message": {
                                "role": "assistant",
                                "content": null,
                                "images": [{
                                    "type": "image_url",
                                    "image_url": { "url": "data:image/png;base64,iVBORw0KGgo=" }
                                }],
                                "videos": [{
                                    "type": "video_url",
                                    "video_url": { "url": "data:video/mp4;base64,AAAAIGZ0eXA=" }
                                }]
                            },
                            "finish_reason": "stop"
                        }],
                        "usage": { "prompt_tokens": 10, "completion_tokens": 25, "total_tokens": 35 }
                    }))
                    .into_response()
                }
            }
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/api/v1", listener.local_addr().unwrap());
    let _handle = tokio::spawn(async move {
        let _ = axum::serve(listener, mm_mock).await;
    });

    let cfg = ProviderNodeConfig {
        listen: "127.0.0.1:0".to_string(),
        health_listen: None,
        public_endpoint: "127.0.0.1:0".to_string(),
        private_key: Some(PROVIDER_PK.to_string()),
        chain_id: 8453,
        max_concurrent: 4,
        verify_on_chain: false,
        timestamp_skew_secs: 300,
        rpc_url: None,
        upstream: UpstreamConfig {
            base_url: url,
            api_key: Some("test-key".to_string()),
            extra_headers: HashMap::new(),
            timeout_secs: 30,
        },
        models: vec![ProviderModelRoute {
            bid_id: TEST_BID_ID.to_string(),
            morpheus_model: "gemini-2.5-flash-image".to_string(),
            upstream_model: "google/gemini-2.5-flash-image".to_string(),
            price_mor_per_day: Some(0.5),
        }],
    };

    let node = start_provider_node(cfg).await.expect("start mm provider");
    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();
    let provider_client = ProviderClient::new(CLIENT_PK, "").await.unwrap();
    provider_client
        .set_endpoint(&node.provider_address, &node.tcp_addr.to_string())
        .await;

    // 1. Non-streaming with null content + images + videos
    let sync_req = json!({
        "model": "gemini-2.5-flash-image",
        "stream": false,
        "modalities": ["image", "text"],
        "messages": [{ "role": "user", "content": "draw a pistachio" }]
    });
    let resp_val = provider_client
        .initiate_and_prompt(
            &node.provider_address,
            &client_rpc.address(),
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &sync_req,
        )
        .await
        .expect("multimodal buffered prompt");
    let parsed: pistachio::ChatResponse = serde_json::from_value(resp_val)
        .expect("ChatResponse must deserialize null content + images + videos");
    assert_eq!(parsed.choices[0].message.content, "");
    assert!(parsed.choices[0].message.has_media());
    assert_eq!(
        parsed.choices[0].message.images.as_ref().unwrap()[0]["image_url"]["url"],
        "data:image/png;base64,iVBORw0KGgo="
    );
    assert_eq!(
        parsed.choices[0].message.videos.as_ref().unwrap()[0]["video_url"]["url"],
        "data:video/mp4;base64,AAAAIGZ0eXA="
    );
    assert_eq!(*captured_modalities.lock().await, json!(["image", "text"]));

    // 2. Streaming with delta.images + delta.videos
    let stream_req = json!({
        "model": "gemini-2.5-flash-image",
        "stream": true,
        "modalities": ["image", "text"],
        "messages": [{ "role": "user", "content": "draw a pistachio streaming" }]
    });
    let mut rx = provider_client
        .initiate_and_prompt_streaming(
            &node.provider_address,
            &client_rpc.address(),
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &stream_req,
        )
        .await
        .expect("multimodal streaming prompt");

    let mut got_image = false;
    let mut got_video = false;
    while let Some(chunk) = rx.recv().await {
        let val = chunk.expect("valid decrypted chunk");
        if val["choices"][0]["delta"]["images"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        {
            got_image = true;
        }
        if val["choices"][0]["delta"]["videos"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        {
            got_video = true;
        }
    }
    assert!(got_image, "streaming delta.images must survive ECIES proxy");
    assert!(got_video, "streaming delta.videos must survive ECIES proxy");

    node.shutdown().await;
}

/// Manual live OpenRouter test (`--ignored`) exercising real text, image, and
/// video models through `pistachio provider` -> ECIES MOR-RPC TCP -> `ProviderClient`.
///
/// Run with:
///   OPENROUTER_API_KEY="sk-or-..." cargo test --test provider_node_e2e live_openrouter -- --ignored --nocapture
#[tokio::test]
#[ignore]
async fn live_openrouter_text_image_video_e2e() {
    use base64::Engine;
    use std::collections::HashMap;

    let api_key = std::env::var("OPENROUTER_API_KEY")
        .expect("Set OPENROUTER_API_KEY to run this ignored live test");

    let mut extra_headers = HashMap::new();
    extra_headers.insert(
        "HTTP-Referer".to_string(),
        "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client".to_string(),
    );
    extra_headers.insert(
        "X-Title".to_string(),
        "Pistachio Provider Live Test".to_string(),
    );

    let cfg = ProviderNodeConfig {
        listen: "127.0.0.1:0".to_string(),
        health_listen: None,
        public_endpoint: "127.0.0.1:0".to_string(),
        private_key: Some(PROVIDER_PK.to_string()),
        chain_id: 8453,
        max_concurrent: 4,
        verify_on_chain: false,
        timestamp_skew_secs: 300,
        rpc_url: None,
        upstream: UpstreamConfig {
            base_url: "https://openrouter.ai/api/v1".to_string(),
            api_key: Some(api_key),
            extra_headers,
            timeout_secs: 120,
        },
        models: vec![
            ProviderModelRoute {
                bid_id: TEST_BID_ID.to_string(),
                morpheus_model: "mistral-nemo".to_string(),
                upstream_model: "mistralai/mistral-nemo".to_string(),
                price_mor_per_day: Some(0.1),
            },
            ProviderModelRoute {
                bid_id: "0x1111111111111111111111111111111111111111111111111111111111111111"
                    .to_string(),
                morpheus_model: "gemini-2.5-flash-image".to_string(),
                upstream_model: "google/gemini-2.5-flash-image".to_string(),
                price_mor_per_day: Some(0.5),
            },
            ProviderModelRoute {
                bid_id: "0x2222222222222222222222222222222222222222222222222222222222222222"
                    .to_string(),
                morpheus_model: "gemini-omni-1.1-flash".to_string(),
                upstream_model: "google/gemini-omni-1.1-flash".to_string(),
                price_mor_per_day: Some(0.5),
            },
        ],
    };

    let node = start_provider_node(cfg)
        .await
        .expect("start live openrouter provider");
    let client_rpc = MorRpc::new(CLIENT_PK).unwrap();
    let provider_client = ProviderClient::new(CLIENT_PK, "").await.unwrap();
    provider_client
        .set_endpoint(&node.provider_address, &node.tcp_addr.to_string())
        .await;

    // 1. Live Text (streaming ECIES) — mistralai/mistral-nemo
    let text_req = json!({
        "model": "mistral-nemo",
        "stream": true,
        "max_tokens": 32,
        "messages": [{ "role": "user", "content": "Reply with exactly: PISTACHIO_OPENROUTER_TEXT_OK" }]
    });
    let mut rx = provider_client
        .initiate_and_prompt_streaming(
            &node.provider_address,
            &client_rpc.address(),
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &text_req,
        )
        .await
        .expect("live text stream");
    let mut text_out = String::new();
    while let Some(c) = rx.recv().await {
        let v = c.expect("text chunk");
        if let Some(d) = v["choices"][0]["delta"]["content"].as_str() {
            text_out.push_str(d);
        }
    }
    println!("[1/3 TEXT] mistral-nemo -> {:?}", text_out);
    assert!(!text_out.trim().is_empty(), "text reply must be non-empty");

    // 2. Live Image Generation (buffered ECIES) — google/gemini-2.5-flash-image
    let img_req = json!({
        "model": "gemini-2.5-flash-image",
        "stream": false,
        "modalities": ["image", "text"],
        "messages": [{ "role": "user", "content": "Generate a tiny minimalist glowing green pistachio icon on black background." }]
    });
    let img_val = provider_client
        .initiate_and_prompt(
            &node.provider_address,
            &client_rpc.address(),
            "0x1000000000000000000000000000000000000000000000000000000000000099",
            "0x1111111111111111111111111111111111111111111111111111111111111111",
            "1000000000000000000",
            &img_req,
        )
        .await
        .expect("live image prompt");
    let img_resp: pistachio::ChatResponse =
        serde_json::from_value(img_val.clone()).expect("deserialize live image ChatResponse");
    let images = img_resp.choices[0].message.images.as_ref();
    println!(
        "[2/3 IMAGE] content={:?} images_count={} keys={:?}",
        img_resp.choices[0].message.content,
        images.map(|v| v.len()).unwrap_or(0),
        img_val["choices"][0]["message"]
            .as_object()
            .map(|o| o.keys().cloned().collect::<Vec<_>>())
    );
    assert!(
        images.is_some_and(|v| !v.is_empty()),
        "Expected generated image in choices[0].message.images; raw message keys: {:?}",
        img_val["choices"][0]["message"]
            .as_object()
            .map(|o| o.keys().cloned().collect::<Vec<_>>())
    );
    if let Some(url) = images.unwrap()[0]["image_url"]["url"].as_str() {
        if let Some((_, b64)) = url.split_once("base64,") {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .expect("decode generated image base64");
            println!(
                "[2/3 IMAGE] Decoded real image bytes: {} bytes",
                bytes.len()
            );
            if let Ok(out_path) = std::env::var("PISTACHIO_TEST_IMAGE_OUT") {
                std::fs::write(&out_path, &bytes).expect("write image out");
                println!("[2/3 IMAGE] Saved generated image to {}", out_path);
            }
            assert!(bytes.len() > 1000, "real image must be > 1KB");
        }
    }

    // 3. Live Video Generation check — google/gemini-omni-1.1-flash
    let vid_req = json!({
        "model": "gemini-omni-1.1-flash",
        "stream": false,
        "modalities": ["video", "text"],
        "messages": [{ "role": "user", "content": "Generate a very short 2-second animation of a glowing green dot pulsing on black." }]
    });
    match provider_client
        .initiate_and_prompt(
            &node.provider_address,
            &client_rpc.address(),
            "0x2000000000000000000000000000000000000000000000000000000000000099",
            "0x2222222222222222222222222222222222222222222222222222222222222222",
            "1000000000000000000",
            &vid_req,
        )
        .await
    {
        Ok(vid_val) => {
            let msg = &vid_val["choices"][0]["message"];
            let keys = msg
                .as_object()
                .map(|o| o.keys().cloned().collect::<Vec<_>>());
            let preview: String = serde_json::to_string(&vid_val)
                .unwrap_or_default()
                .chars()
                .take(400)
                .collect();
            println!(
                "[3/3 VIDEO] OK! message keys={:?} preview={}",
                keys, preview
            );
        }
        Err(e) => {
            println!("[3/3 VIDEO] Upstream returned error (expected if model rejects video output or requires different params): {}", e);
        }
    }

    node.shutdown().await;
}
