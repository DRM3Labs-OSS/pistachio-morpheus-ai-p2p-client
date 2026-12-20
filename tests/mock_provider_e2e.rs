//! End-to-end Morpheus P2P wire-protocol integration tests backed by an
//! in-process Mock MOR-RPC TCP Provider.
//!
//! Runs completely offline in GitHub Actions CI with zero MOR, zero ETH, and
//! zero external network calls, while exercising real TCP framing, secp256k1
//! ECDSA signatures, and go-ethereum ECIES encryption/decryption.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use k256::ecdsa::SigningKey;
use pistachio::anthropic::{
    from_anthropic, to_anthropic, AnthropicRequest, AnthropicSystem, ResponseContentBlock,
};
use pistachio::inference::{ChatResponse, Choice, Message, MessageRole, Usage};
use pistachio::morrpc::MorRpc;
use pistachio::provider::ProviderClient;
use sha3::{Digest, Keccak256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::RwLock;

struct MockProviderConfig {
    /// Maximum simultaneous `session.prompt` streams before returning `no capacity`.
    max_concurrent: usize,
    /// Delay per streaming chunk so concurrency tests can overlap reliably.
    chunk_delay: Duration,
}

impl Default for MockProviderConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 8,
            chunk_delay: Duration::from_millis(5),
        }
    }
}

struct MockProvider {
    addr: String,
    provider_address: String,
    active_streams: Arc<AtomicUsize>,
    total_prompts: Arc<AtomicUsize>,
    _handle: tokio::task::JoinHandle<()>,
}

impl MockProvider {
    async fn start(config: MockProviderConfig) -> Self {
        let provider_rpc = Arc::new(MorRpc::ephemeral());
        let provider_address = provider_rpc.address();
        let provider_pubkey = provider_rpc.public_key_hex();

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock provider");
        let addr = listener.local_addr().expect("local_addr").to_string();

        let active_streams = Arc::new(AtomicUsize::new(0));
        let total_prompts = Arc::new(AtomicUsize::new(0));
        let client_pubkeys: Arc<RwLock<std::collections::HashMap<String, String>>> =
            Arc::new(RwLock::new(std::collections::HashMap::new()));

        let active_bg = Arc::clone(&active_streams);
        let prompts_bg = Arc::clone(&total_prompts);
        let pubkeys_bg = Arc::clone(&client_pubkeys);

        let handle = tokio::spawn(async move {
            while let Ok((mut socket, _peer)) = listener.accept().await {
                let rpc = Arc::clone(&provider_rpc);
                let pubkey = provider_pubkey.clone();
                let active = Arc::clone(&active_bg);
                let prompts = Arc::clone(&prompts_bg);
                let known_keys = Arc::clone(&pubkeys_bg);
                let max_concurrent = config.max_concurrent;
                let chunk_delay = config.chunk_delay;

                tokio::spawn(async move {
                    let mut req_buf = Vec::new();
                    if socket.read_to_end(&mut req_buf).await.is_err() || req_buf.is_empty() {
                        return;
                    }
                    let req_json: serde_json::Value = match serde_json::from_slice(&req_buf) {
                        Ok(v) => v,
                        Err(_) => return,
                    };
                    let id = req_json
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("1")
                        .to_string();
                    let method = req_json
                        .get("method")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let params = req_json.get("params").cloned().unwrap_or_default();

                    match method {
                        "session.request" => {
                            let user = params
                                .get("user")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let client_key = params
                                .get("key")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string();
                            let bid_id = params
                                .get("bidid")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default();

                            if !client_key.is_empty() {
                                known_keys.write().await.insert("latest".into(), client_key);
                            }

                            // Build a 128-byte ABI-like approval with bid_id in bytes 0..32
                            let mut approval = vec![0u8; 128];
                            if let Ok(bid_bytes) = hex::decode(bid_id.trim_start_matches("0x")) {
                                let len = bid_bytes.len().min(32);
                                approval[..len].copy_from_slice(&bid_bytes[..len]);
                            }
                            let approval_hex = format!("0x{}", hex::encode(&approval));
                            let sig_hex = rpc.sign_raw(&approval).expect("sign approval");

                            let resp = serde_json::json!({
                                "id": id,
                                "result": {
                                    "user": user,
                                    "message": pubkey,
                                    "approval": approval_hex,
                                    "approvalSig": sig_hex,
                                }
                            });
                            let _ = socket.write_all(format!("{}\n", resp).as_bytes()).await;
                        }
                        "session.prompt" => {
                            prompts.fetch_add(1, Ordering::SeqCst);
                            let prev = active.fetch_add(1, Ordering::SeqCst);
                            if prev >= max_concurrent {
                                active.fetch_sub(1, Ordering::SeqCst);
                                let err_resp = serde_json::json!({
                                    "id": id,
                                    "error": {
                                        "code": -32000,
                                        "message": "no capacity"
                                    }
                                });
                                let _ =
                                    socket.write_all(format!("{}\n", err_resp).as_bytes()).await;
                                return;
                            }

                            let msg_raw = params
                                .get("message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("{}");
                            let prompt_json: serde_json::Value =
                                serde_json::from_str(msg_raw).unwrap_or_default();
                            let is_stream = prompt_json
                                .get("stream")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let model = prompt_json
                                .get("model")
                                .and_then(|v| v.as_str())
                                .unwrap_or("mock-model")
                                .to_string();

                            // Concatenate all message content to verify wire integrity (e.g. 100K prompts)
                            let mut total_chars = 0usize;
                            let mut all_text = String::new();
                            if let Some(msgs) =
                                prompt_json.get("messages").and_then(|v| v.as_array())
                            {
                                for m in msgs {
                                    if let Some(c) = m.get("content").and_then(|v| v.as_str()) {
                                        total_chars += c.len();
                                        all_text.push_str(c);
                                        all_text.push('\n');
                                    }
                                }
                            }
                            let prompt_tokens = (total_chars / 4).max(1) as u32;

                            // Extract any needle markers (START-..., MID-..., END-...) for 100K tests
                            let mut needles = Vec::new();
                            for tag in ["NEEDLE_START_42", "NEEDLE_MID_99", "NEEDLE_END_77"] {
                                if all_text.contains(tag) {
                                    needles.push(tag);
                                }
                            }
                            let reply_text = if !needles.is_empty() {
                                format!("RECALL:{} chars={}", needles.join(","), total_chars)
                            } else {
                                format!("Mock reply from {} (chars={})", model, total_chars)
                            };

                            let client_pubkey = known_keys.read().await.get("latest").cloned();

                            let encrypt_payload = |plain: &str| -> String {
                                if let Some(ref pk) = client_pubkey {
                                    rpc.encrypt(plain.as_bytes(), pk)
                                        .unwrap_or_else(|_| plain.to_string())
                                } else {
                                    plain.to_string()
                                }
                            };

                            if is_stream {
                                let chunks = vec![
                                    serde_json::json!({
                                        "id": "chatcmpl-mock",
                                        "object": "chat.completion.chunk",
                                        "model": model,
                                        "choices": [{
                                            "index": 0,
                                            "delta": { "reasoning_content": "thinking step" },
                                            "finish_reason": null
                                        }]
                                    })
                                    .to_string(),
                                    serde_json::json!({
                                        "id": "chatcmpl-mock",
                                        "object": "chat.completion.chunk",
                                        "model": model,
                                        "choices": [{
                                            "index": 0,
                                            "delta": { "content": reply_text },
                                            "finish_reason": null
                                        }]
                                    })
                                    .to_string(),
                                    serde_json::json!({
                                        "id": "chatcmpl-mock",
                                        "object": "chat.completion.chunk",
                                        "model": model,
                                        "choices": [{
                                            "index": 0,
                                            "delta": {},
                                            "finish_reason": "stop"
                                        }],
                                        "usage": {
                                            "prompt_tokens": prompt_tokens,
                                            "completion_tokens": 12,
                                            "total_tokens": prompt_tokens + 12
                                        }
                                    })
                                    .to_string(),
                                    "[DONE]".to_string(),
                                ];

                                for plain in chunks {
                                    tokio::time::sleep(chunk_delay).await;
                                    let encrypted = encrypt_payload(&plain);
                                    let frame = serde_json::json!({
                                        "id": id,
                                        "result": { "message": encrypted }
                                    });
                                    if socket
                                        .write_all(format!("{}\n", frame).as_bytes())
                                        .await
                                        .is_err()
                                    {
                                        break;
                                    }
                                    let _ = socket.flush().await;
                                }
                            } else {
                                tokio::time::sleep(chunk_delay).await;
                                let completion = serde_json::json!({
                                    "id": "chatcmpl-mock-sync",
                                    "object": "chat.completion",
                                    "model": model,
                                    "choices": [{
                                        "index": 0,
                                        "message": {
                                            "role": "assistant",
                                            "content": reply_text
                                        },
                                        "finish_reason": "stop"
                                    }],
                                    "usage": {
                                        "prompt_tokens": prompt_tokens,
                                        "completion_tokens": 12,
                                        "total_tokens": prompt_tokens + 12
                                    }
                                })
                                .to_string();
                                let encrypted = encrypt_payload(&completion);
                                let frame = serde_json::json!({
                                    "id": id,
                                    "result": { "message": encrypted }
                                });
                                let _ = socket.write_all(format!("{}\n", frame).as_bytes()).await;
                            }

                            active.fetch_sub(1, Ordering::SeqCst);
                        }
                        "session.report" => {
                            let session_hex = params
                                .get("message")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default();
                            // 224-byte ABI-like receipt with session_id in bytes 0..32
                            let mut receipt = vec![0u8; 224];
                            if let Ok(sid_bytes) = hex::decode(session_hex.trim_start_matches("0x"))
                            {
                                let len = sid_bytes.len().min(32);
                                receipt[..len].copy_from_slice(&sid_bytes[..len]);
                            }
                            let sig_hex = rpc.sign_raw(&receipt).expect("sign report");
                            let resp = serde_json::json!({
                                "id": id,
                                "result": {
                                    "message": format!("0x{}", hex::encode(&receipt)),
                                    "signedReport": sig_hex,
                                }
                            });
                            let _ = socket.write_all(format!("{}\n", resp).as_bytes()).await;
                        }
                        _ => {
                            let err_resp = serde_json::json!({
                                "id": id,
                                "error": { "code": -32601, "message": "method not found" }
                            });
                            let _ = socket.write_all(format!("{}\n", err_resp).as_bytes()).await;
                        }
                    }
                    let _ = socket.shutdown().await;
                });
            }
        });

        Self {
            addr,
            provider_address,
            active_streams,
            total_prompts,
            _handle: handle,
        }
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }
}

fn ephemeral_client_key_hex() -> String {
    let sk = SigningKey::random(&mut rand::rngs::OsRng);
    format!("0x{}", hex::encode(sk.to_bytes()))
}

const TEST_BID_ID: &str = "0x1111111111111111111111111111111111111111111111111111111111111111";
const TEST_SESSION_ID: &str = "0x2222222222222222222222222222222222222222222222222222222222222222";

#[tokio::test]
async fn mock_provider_session_request_verifies_ecdsa_and_bid_id() {
    let provider = MockProvider::start(MockProviderConfig::default()).await;
    let client_rpc = MorRpc::ephemeral();

    let (recovered_addr, approval, approval_sig) = client_rpc
        .initiate_session(&provider.url(), TEST_BID_ID, "1000000000000000000")
        .await
        .expect("session.request should verify signature and bid_id");

    assert_eq!(
        recovered_addr.to_lowercase(),
        provider.provider_address.to_lowercase()
    );
    assert_eq!(approval.len(), 128);
    assert_eq!(approval_sig.len(), 65);
}

#[tokio::test]
async fn mock_provider_non_streaming_ecies_roundtrip() {
    let provider = MockProvider::start(MockProviderConfig::default()).await;
    let client_key = ephemeral_client_key_hex();
    let user_addr = MorRpc::new(&client_key).unwrap().address();

    let pc = ProviderClient::new(&client_key, "").await.unwrap();
    pc.set_endpoint(&provider.provider_address, &provider.addr)
        .await;

    let req = serde_json::json!({
        "model": "deepseek-v4-flash",
        "stream": false,
        "messages": [{"role": "user", "content": "hello morpheus"}]
    });

    let resp = pc
        .initiate_and_prompt(
            &provider.provider_address,
            &user_addr,
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &req,
        )
        .await
        .expect("ECIES non-stream inference should succeed");

    let content = resp["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("");
    assert!(content.contains("deepseek-v4-flash"), "got: {content}");
    assert_eq!(resp["usage"]["completion_tokens"], 12);
    assert_eq!(provider.total_prompts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn mock_provider_streaming_ecies_reasoning_and_100k_prompt_integrity() {
    let provider = MockProvider::start(MockProviderConfig::default()).await;
    let client_key = ephemeral_client_key_hex();
    let user_addr = MorRpc::new(&client_key).unwrap().address();

    let pc = ProviderClient::new(&client_key, "").await.unwrap();
    pc.set_endpoint(&provider.provider_address, &provider.addr)
        .await;

    // 420,000+ chars (~105K tokens) with START / MID / END needles
    let pad = "a".repeat(210_000);
    let big_prompt = format!("NEEDLE_START_42 {pad} NEEDLE_MID_99 {pad} NEEDLE_END_77");
    let expected_chars = big_prompt.len();

    let req = serde_json::json!({
        "model": "deepseek-v4-flash",
        "stream": true,
        "messages": [{"role": "user", "content": big_prompt}]
    });

    let mut rx = pc
        .initiate_and_prompt_streaming(
            &provider.provider_address,
            &user_addr,
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &req,
        )
        .await
        .expect("100K streaming prompt should start");

    let mut saw_reasoning = false;
    let mut content_acc = String::new();
    let mut prompt_tokens = 0u64;

    while let Some(item) = rx.recv().await {
        let chunk = item.expect("chunk decrypt ok");
        if let Some(r) = chunk["choices"][0]["delta"]["reasoning_content"].as_str() {
            if !r.is_empty() {
                saw_reasoning = true;
            }
        }
        if let Some(c) = chunk["choices"][0]["delta"]["content"].as_str() {
            content_acc.push_str(c);
        }
        if let Some(pt) = chunk["usage"]["prompt_tokens"].as_u64() {
            prompt_tokens = pt;
        }
    }

    assert!(saw_reasoning, "expected reasoning_content delta");
    assert!(
        content_acc.contains("NEEDLE_START_42,NEEDLE_MID_99,NEEDLE_END_77"),
        "expected all 3 needles recalled, got: {content_acc}"
    );
    assert!(
        content_acc.contains(&format!("chars={expected_chars}")),
        "expected full {expected_chars} chars received, got: {content_acc}"
    );
    assert!(
        prompt_tokens >= 100_000,
        "expected >= 100k prompt_tokens, got {prompt_tokens}"
    );
}

#[tokio::test]
async fn mock_provider_enforces_concurrency_cap_with_no_capacity_error() {
    let provider = MockProvider::start(MockProviderConfig {
        max_concurrent: 2,
        chunk_delay: Duration::from_millis(80),
    })
    .await;
    let client_key = ephemeral_client_key_hex();
    let user_addr = MorRpc::new(&client_key).unwrap().address();

    let pc = Arc::new(ProviderClient::new(&client_key, "").await.unwrap());
    pc.set_endpoint(&provider.provider_address, &provider.addr)
        .await;

    // Warm session init once so all 3 prompts hit session.prompt simultaneously
    let warmup = serde_json::json!({
        "model": "deepseek-v4-flash",
        "stream": false,
        "messages": [{"role": "user", "content": "warmup"}]
    });
    pc.initiate_and_prompt(
        &provider.provider_address,
        &user_addr,
        TEST_SESSION_ID,
        TEST_BID_ID,
        "1000000000000000000",
        &warmup,
    )
    .await
    .expect("warmup ok");

    // Fire 3 simultaneous non-stream prompts against max_concurrent=2
    let mut joins = Vec::new();
    for i in 0..3 {
        let pc_c = Arc::clone(&pc);
        let p_addr = provider.provider_address.clone();
        let u_addr = user_addr.clone();
        joins.push(tokio::spawn(async move {
            let req = serde_json::json!({
                "model": "deepseek-v4-flash",
                "stream": false,
                "messages": [{"role": "user", "content": format!("concurrent-{i}")}]
            });
            pc_c.initiate_and_prompt(
                &p_addr,
                &u_addr,
                TEST_SESSION_ID,
                TEST_BID_ID,
                "1000000000000000000",
                &req,
            )
            .await
        }));
    }

    let mut ok_count = 0;
    let mut no_cap_count = 0;
    for j in joins {
        match j.await.unwrap() {
            Ok(_) => ok_count += 1,
            Err(e) if e.to_string().contains("no capacity") => no_cap_count += 1,
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    assert_eq!(ok_count, 2, "expected 2 slots accepted");
    assert_eq!(
        no_cap_count, 1,
        "expected 3rd slot rejected with no capacity"
    );
    assert_eq!(provider.active_streams.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn mock_provider_signed_session_report_recovers_provider_address() {
    let provider = MockProvider::start(MockProviderConfig::default()).await;
    let client_key = ephemeral_client_key_hex();
    let pc = ProviderClient::new(&client_key, "").await.unwrap();

    let (receipt, sig) = pc
        .request_provider_report(&provider.url(), TEST_SESSION_ID)
        .await
        .expect("session.report should succeed");

    assert_eq!(receipt.len(), 224);
    assert_eq!(sig.len(), 65);

    let hash: [u8; 32] = Keccak256::digest(&receipt).into();
    let recovered = MorRpc::recover_signer(&hash, &sig).expect("recover signer");
    assert_eq!(
        recovered.to_lowercase(),
        provider.provider_address.to_lowercase()
    );
}

#[tokio::test]
async fn mock_provider_anthropic_claude_code_array_system_roundtrip() {
    let provider = MockProvider::start(MockProviderConfig::default()).await;
    let client_key = ephemeral_client_key_hex();
    let user_addr = MorRpc::new(&client_key).unwrap().address();

    let pc = ProviderClient::new(&client_key, "").await.unwrap();
    pc.set_endpoint(&provider.provider_address, &provider.addr)
        .await;

    // Claude Code sends `system` as an array of text content blocks
    let anth_req: AnthropicRequest = serde_json::from_value(serde_json::json!({
        "model": "qwen3-next-80b",
        "max_tokens": 256,
        "system": [
            { "type": "text", "text": "You are Claude Code." },
            { "type": "text", "text": "Be concise." }
        ],
        "messages": [
            { "role": "user", "content": "Say hi." }
        ]
    }))
    .expect("parse AnthropicRequest with array system blocks");

    assert!(matches!(anth_req.system, Some(AnthropicSystem::Blocks(_))));

    let chat_req = from_anthropic(anth_req);
    let wire_payload = serde_json::json!({
        "model": chat_req.model,
        "stream": false,
        "messages": chat_req.messages.iter().map(|m| serde_json::json!({
            "role": match m.role {
                MessageRole::System => "system",
                MessageRole::User => "user",
                MessageRole::Assistant => "assistant",
            },
            "content": m.content,
        })).collect::<Vec<_>>(),
    });

    let raw = pc
        .initiate_and_prompt(
            &provider.provider_address,
            &user_addr,
            TEST_SESSION_ID,
            TEST_BID_ID,
            "1000000000000000000",
            &wire_payload,
        )
        .await
        .expect("wire inference ok");

    let chat_resp = ChatResponse {
        id: raw["id"].as_str().unwrap_or("id").to_string(),
        object: "chat.completion".to_string(),
        created: 0,
        model: "qwen3-next-80b".to_string(),
        choices: vec![Choice {
            index: 0,
            message: Message::assistant(raw["choices"][0]["message"]["content"].as_str().unwrap()),
            finish_reason: "stop".to_string(),
        }],
        usage: Usage {
            prompt_tokens: raw["usage"]["prompt_tokens"].as_u64().unwrap() as u32,
            completion_tokens: raw["usage"]["completion_tokens"].as_u64().unwrap() as u32,
            total_tokens: raw["usage"]["total_tokens"].as_u64().unwrap() as u32,
        },
    };

    let anth_resp = to_anthropic(chat_resp);
    assert_eq!(anth_resp.model, "qwen3-next-80b");
    assert!(anth_resp.usage.input_tokens > 0);
    assert_eq!(anth_resp.usage.output_tokens, 12);
    match &anth_resp.content[0] {
        ResponseContentBlock::Text { text } => assert!(text.contains("qwen3-next-80b")),
        other => panic!("expected text block, got: {other:?}"),
    }
}
