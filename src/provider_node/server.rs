//! Morpheus Provider MOR-RPC TCP server + optional HTTP health/status server.
//!
//! Speaks the exact Morpheus P2P wire protocol (`network.ping`,
//! `session.request`, `session.prompt`, `session.report`) over raw TCP with
//! secp256k1 ECDSA authentication and go-ethereum ECIES encryption, proxying
//! inference prompts to any OpenAI-compatible HTTP upstream.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

use crate::contracts::ContractClient;
use crate::error::{Error, Result};
use crate::morrpc::MorRpc;

use super::config::ProviderNodeConfig;
use super::protocol::{
    encode_close_report, encode_session_approval, sign_abi_for_chain, verify_session_prompt,
    verify_session_report, verify_session_request, verify_timestamp_skew,
};
use super::sessions::SessionTracker;
use super::upstream::UpstreamProxy;

const MAX_REQUEST_BYTES: usize = 10 * 1024 * 1024; // 10 MB
const READ_TIMEOUT: Duration = Duration::from_secs(15);

/// Live runtime telemetry for the provider node.
#[derive(Debug, Default)]
pub struct ProviderTelemetry {
    pub active_streams: AtomicUsize,
    pub total_requests: AtomicU64,
    pub total_prompts: AtomicU64,
    pub total_reports: AtomicU64,
    pub total_errors: AtomicU64,
}

/// Shared state across accepted TCP connections and the optional HTTP health server.
pub struct ProviderState {
    pub config: ProviderNodeConfig,
    pub rpc: MorRpc,
    pub provider_address: String,
    pub provider_pubkey: String,
    pub upstream: UpstreamProxy,
    pub sessions: SessionTracker,
    pub telemetry: ProviderTelemetry,
}

/// Running provider node handle (allows programmatic control in tests and CLI).
pub struct RunningProviderNode {
    pub tcp_addr: SocketAddr,
    pub health_addr: Option<SocketAddr>,
    pub provider_address: String,
    pub state: Arc<ProviderState>,
    shutdown: Arc<Notify>,
    tcp_task: tokio::task::JoinHandle<()>,
    health_task: Option<tokio::task::JoinHandle<()>>,
}

impl RunningProviderNode {
    /// Signal graceful shutdown and await listener tasks.
    pub async fn shutdown(self) {
        self.shutdown.notify_waiters();
        let _ = self.tcp_task.await;
        if let Some(h) = self.health_task {
            let _ = h.await;
        }
    }
}

struct ActiveStreamGuard<'a>(&'a AtomicUsize);

impl Drop for ActiveStreamGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Bind and start the Morpheus Provider MOR-RPC TCP server (and optional HTTP
/// health/status endpoint) in the background.
pub async fn start_provider_node(mut config: ProviderNodeConfig) -> Result<RunningProviderNode> {
    use zeroize::Zeroize;

    config.validate()?;

    let mut pk = config.private_key.take().ok_or_else(|| {
        Error::config(
            "Provider private key not configured. Set PROVIDER_PRIVATE_KEY env var or `private_key` in provider.toml.",
        )
    })?;
    let rpc = MorRpc::new(&pk);
    pk.zeroize();
    let rpc = rpc?;
    let provider_address = rpc.address();
    let provider_pubkey = rpc.public_key_hex();

    let upstream = UpstreamProxy::new(&config.upstream)?;
    // Scrub upstream API key copy from stored config once UpstreamProxy has built its headers.
    if let Some(mut key) = config.upstream.api_key.take() {
        key.zeroize();
    }

    let contracts = if config.verify_on_chain {
        let rpc_url = config
            .rpc_url
            .clone()
            .unwrap_or_else(crate::rpc::preferred_rpc_url);
        Some(Arc::new(ContractClient::new(&rpc_url).await?))
    } else {
        None
    };

    let sessions = SessionTracker::new(provider_address.clone(), config.verify_on_chain, contracts);

    let state = Arc::new(ProviderState {
        config: config.clone(),
        rpc,
        provider_address: provider_address.clone(),
        provider_pubkey,
        upstream,
        sessions,
        telemetry: ProviderTelemetry::default(),
    });

    let listener = TcpListener::bind(&config.listen).await.map_err(|e| {
        Error::config(format!(
            "Failed to bind provider MOR-RPC TCP listener on {}: {}",
            config.listen, e
        ))
    })?;
    let tcp_addr = listener
        .local_addr()
        .map_err(|e| Error::sdk("tcp_addr", e.to_string()))?;

    let shutdown = Arc::new(Notify::new());
    let shutdown_tcp = Arc::clone(&shutdown);
    let state_tcp = Arc::clone(&state);

    let tcp_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = shutdown_tcp.notified() => {
                    tracing::info!("Provider MOR-RPC TCP server shutting down");
                    break;
                }
                accept_res = listener.accept() => {
                    match accept_res {
                        Ok((socket, peer)) => {
                            let st = Arc::clone(&state_tcp);
                            tokio::spawn(async move {
                                handle_connection(socket, peer, st).await;
                            });
                        }
                        Err(e) => {
                            tracing::warn!("Provider TCP accept error: {}", e);
                        }
                    }
                }
            }
        }
    });

    #[cfg(feature = "server")]
    let (health_addr, health_task) = if let Some(ref h_listen) = config.health_listen {
        let h_listener = TcpListener::bind(h_listen).await.map_err(|e| {
            Error::config(format!(
                "Failed to bind provider health HTTP listener on {}: {}",
                h_listen, e
            ))
        })?;
        let addr = h_listener
            .local_addr()
            .map_err(|e| Error::sdk("health_addr", e.to_string()))?;
        let h_state = Arc::clone(&state);
        let h_shutdown = Arc::clone(&shutdown);
        let handle = tokio::spawn(async move {
            let app = build_health_router(h_state);
            let _ = axum::serve(h_listener, app)
                .with_graceful_shutdown(async move {
                    h_shutdown.notified().await;
                })
                .await;
        });
        (Some(addr), Some(handle))
    } else {
        (None, None)
    };

    #[cfg(not(feature = "server"))]
    let (health_addr, health_task) = (None, None);

    Ok(RunningProviderNode {
        tcp_addr,
        health_addr,
        provider_address,
        state,
        shutdown,
        tcp_task,
        health_task,
    })
}

#[cfg(feature = "server")]
fn build_health_router(state: Arc<ProviderState>) -> axum::Router {
    use axum::extract::State;
    use axum::routing::get;
    use axum::Json;

    async fn health(State(st): State<Arc<ProviderState>>) -> Json<Value> {
        Json(json!({
            "status": "ok",
            "product": "pistachio-provider",
            "version": env!("CARGO_PKG_VERSION"),
            "provider": st.provider_address,
        }))
    }

    async fn status(State(st): State<Arc<ProviderState>>) -> Json<Value> {
        let tracked = st.sessions.tracked_count().await;
        Json(json!({
            "status": "ok",
            "version": env!("CARGO_PKG_VERSION"),
            "provider": st.provider_address,
            "public_endpoint": st.config.public_endpoint,
            "chain_id": st.config.chain_id,
            "verify_on_chain": st.config.verify_on_chain,
            "max_concurrent": st.config.max_concurrent,
            "active_streams": st.telemetry.active_streams.load(Ordering::Relaxed),
            "tracked_sessions": tracked,
            "total_requests": st.telemetry.total_requests.load(Ordering::Relaxed),
            "total_prompts": st.telemetry.total_prompts.load(Ordering::Relaxed),
            "total_reports": st.telemetry.total_reports.load(Ordering::Relaxed),
            "total_errors": st.telemetry.total_errors.load(Ordering::Relaxed),
            "models": st.config.models.iter().map(|m| json!({
                "bid_id": m.bid_id,
                "morpheus_model": m.morpheus_model,
                "upstream_model": m.upstream_model,
            })).collect::<Vec<_>>(),
        }))
    }

    axum::Router::new()
        .route("/health", get(health))
        .route("/status", get(status))
        .with_state(state)
}

async fn handle_connection(mut socket: TcpStream, peer: SocketAddr, state: Arc<ProviderState>) {
    let req_bytes = match read_json_frame(&mut socket).await {
        Ok(b) if !b.is_empty() => b,
        Ok(_) => return,
        Err(e) => {
            tracing::debug!(peer = %peer, error = %e, "Provider TCP read failed");
            return;
        }
    };

    let req_json: Value = match serde_json::from_slice(&req_bytes) {
        Ok(v) => v,
        Err(e) => {
            let _ =
                write_json_error(&mut socket, "0", -32700, &format!("Parse error: {}", e)).await;
            let _ = socket.shutdown().await;
            return;
        }
    };

    let id = req_json
        .get("id")
        .and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| Some(v.to_string()))
        })
        .unwrap_or_else(|| "1".to_string());
    let method = req_json
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let params = req_json.get("params").cloned().unwrap_or(Value::Null);

    match method {
        "network.ping" => {
            let resp = json!({
                "id": id,
                "result": {
                    "version": format!("pistachio-provider/{}", env!("CARGO_PKG_VERSION")),
                    "provider": state.provider_address,
                }
            });
            let _ = write_json_line(&mut socket, &resp).await;
        }
        "session.request" => {
            state
                .telemetry
                .total_requests
                .fetch_add(1, Ordering::Relaxed);
            if let Err(e) = handle_session_request(&mut socket, &id, &params, &state).await {
                state.telemetry.total_errors.fetch_add(1, Ordering::Relaxed);
                let _ = write_json_error(&mut socket, &id, -32000, &e.to_string()).await;
            }
        }
        "session.prompt" => {
            state
                .telemetry
                .total_prompts
                .fetch_add(1, Ordering::Relaxed);
            if let Err(e) = handle_session_prompt(&mut socket, &id, &params, &state).await {
                state.telemetry.total_errors.fetch_add(1, Ordering::Relaxed);
                let _ = write_json_error(&mut socket, &id, -32000, &e.to_string()).await;
            }
        }
        "session.report" => {
            state
                .telemetry
                .total_reports
                .fetch_add(1, Ordering::Relaxed);
            if let Err(e) = handle_session_report(&mut socket, &id, &params, &state).await {
                state.telemetry.total_errors.fetch_add(1, Ordering::Relaxed);
                let _ = write_json_error(&mut socket, &id, -32000, &e.to_string()).await;
            }
        }
        other => {
            state.telemetry.total_errors.fetch_add(1, Ordering::Relaxed);
            let _ = write_json_error(
                &mut socket,
                &id,
                -32601,
                &format!("Method not found: {}", other),
            )
            .await;
        }
    }

    let _ = socket.shutdown().await;
}

async fn handle_session_request(
    socket: &mut TcpStream,
    id: &str,
    params: &Value,
    state: &ProviderState,
) -> Result<()> {
    let signature = req_str(params, "signature")?;
    let user = req_str(params, "user")?;
    let key = req_str(params, "key")?;
    let spend = req_str(params, "spend")?;
    let bidid = req_str(params, "bidid")?;
    let timestamp = params
        .get("timestamp")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| Error::sdk("invalid_params", "Missing timestamp"))?;

    verify_timestamp_skew(timestamp, state.config.timestamp_skew_secs)?;
    let verified = verify_session_request(signature, user, key, spend, timestamp, bidid)?;

    // Check configured route for this bid.
    if state.config.resolve_route(Some(bidid), None).is_none() {
        return Err(Error::sdk(
            "unknown_bid",
            format!("Bid {} is not offered by this provider", bidid),
        ));
    }

    // Check concurrency gate on session.request as well.
    if state.telemetry.active_streams.load(Ordering::SeqCst) >= state.config.max_concurrent {
        return Err(Error::sdk("no_capacity", "Provider at capacity"));
    }

    // Remember client's ECIES pubkey (prefer explicit `key`, fallback to recovered).
    let client_pk = if !key.trim().is_empty() {
        key
    } else {
        &verified.pubkey_hex
    };
    state.sessions.remember_user_pubkey(user, client_pk).await;

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let approval = encode_session_approval(bidid, state.config.chain_id, user, now_ms)?;
    let approval_sig = sign_abi_for_chain(&state.rpc, &approval)?;

    let resp = json!({
        "id": id,
        "result": {
            "user": user,
            "message": state.provider_pubkey,
            "approval": format!("0x{}", hex::encode(&approval)),
            "approvalSig": approval_sig,
            "timestamp": now_ms,
        }
    });
    write_json_line(socket, &resp).await
}

async fn handle_session_prompt(
    socket: &mut TcpStream,
    id: &str,
    params: &Value,
    state: &ProviderState,
) -> Result<()> {
    let signature = req_str(params, "signature")?;
    let sessionid = req_str(params, "sessionid")?;
    let message = req_str(params, "message")?;
    let timestamp = params
        .get("timestamp")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| Error::sdk("invalid_params", "Missing timestamp"))?;

    verify_timestamp_skew(timestamp, state.config.timestamp_skew_secs)?;
    let verified = verify_session_prompt(signature, sessionid, message, timestamp)?;

    let session = state
        .sessions
        .authorize_session(sessionid, &verified.address, false)
        .await?;

    // Enforce max_concurrent with RAII drop guard.
    let prev = state
        .telemetry
        .active_streams
        .fetch_add(1, Ordering::SeqCst);
    let _guard = ActiveStreamGuard(&state.telemetry.active_streams);
    if prev >= state.config.max_concurrent {
        return Err(Error::sdk("no_capacity", "no capacity"));
    }

    // Decrypt ECIES prompt if encrypted, otherwise parse as plain JSON.
    let plain_prompt = decode_incoming_prompt(&state.rpc, message)?;
    let prompt_json: Value = serde_json::from_str(&plain_prompt).map_err(|e| {
        Error::sdk(
            "invalid_prompt",
            format!("Prompt payload is not valid JSON: {}", e),
        )
    })?;

    let requested_model = prompt_json.get("model").and_then(|v| v.as_str());
    let route = state
        .config
        .resolve_route(
            (!session.bid_id.is_empty()).then_some(session.bid_id.as_str()),
            requested_model,
        )
        .ok_or_else(|| {
            Error::sdk(
                "unknown_model",
                format!(
                    "No upstream route configured for model {:?}",
                    requested_model
                ),
            )
        })?;

    // Use remembered client ECIES pubkey or fall back to the ECDSA-recovered pubkey
    // (guarantees seamless ECIES encryption even across provider restarts!).
    let client_pubkey = state
        .sessions
        .known_user_pubkey(&verified.address)
        .await
        .unwrap_or(verified.pubkey_hex);

    let metrics = state
        .upstream
        .forward_prompt(
            id,
            prompt_json,
            &route.upstream_model,
            &client_pubkey,
            &state.rpc,
            socket,
        )
        .await?;

    state
        .sessions
        .record_prompt_metrics(sessionid, metrics)
        .await;
    Ok(())
}

async fn handle_session_report(
    socket: &mut TcpStream,
    id: &str,
    params: &Value,
    state: &ProviderState,
) -> Result<()> {
    let signature = req_str(params, "signature")?;
    let sessionid = req_str(params, "message")?;
    let timestamp = params
        .get("timestamp")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| Error::sdk("invalid_params", "Missing timestamp"))?;

    verify_timestamp_skew(timestamp, state.config.timestamp_skew_secs)?;
    let verified = verify_session_report(signature, sessionid, timestamp)?;

    let session = state
        .sessions
        .authorize_session(sessionid, &verified.address, true)
        .await?;

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let receipt = encode_close_report(
        sessionid,
        state.config.chain_id,
        now_ms,
        session.avg_tps_scaled_1000(),
        session.avg_ttft_ms(),
        session.total_input_tokens.min(u32::MAX as u64) as u32,
        session.total_output_tokens.min(u32::MAX as u64) as u32,
    )?;
    let signed_report = sign_abi_for_chain(&state.rpc, &receipt)?;

    let resp = json!({
        "id": id,
        "result": {
            "message": format!("0x{}", hex::encode(&receipt)),
            "signedReport": signed_report,
        }
    });
    write_json_line(socket, &resp).await
}

fn decode_incoming_prompt(rpc: &MorRpc, raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        return Ok(trimmed.to_string());
    }
    let hex_body = trimmed.strip_prefix("0x").unwrap_or(trimmed);
    if hex_body.len() > 100
        && hex_body.starts_with("04")
        && hex_body.chars().all(|c| c.is_ascii_hexdigit())
    {
        let decrypted = rpc.decrypt(trimmed)?;
        return String::from_utf8(decrypted)
            .map_err(|e| Error::sdk("decrypt", format!("Decrypted prompt not UTF-8: {}", e)));
    }
    Ok(trimmed.to_string())
}

fn req_str<'a>(params: &'a Value, field: &str) -> Result<&'a str> {
    params.get(field).and_then(|v| v.as_str()).ok_or_else(|| {
        Error::sdk(
            "invalid_params",
            format!("Missing string field '{}'", field),
        )
    })
}

async fn read_json_frame(socket: &mut TcpStream) -> Result<Vec<u8>> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let read_fut = async {
        loop {
            let n = socket
                .read(&mut tmp)
                .await
                .map_err(|e| Error::sdk("tcp_read", e.to_string()))?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
            if buf.len() > MAX_REQUEST_BYTES {
                return Err(Error::sdk("rpc_too_large", "Request exceeds 10MB limit"));
            }
            if serde_json::from_slice::<Value>(&buf).is_ok() {
                break;
            }
        }
        Ok::<(), Error>(())
    };

    tokio::time::timeout(READ_TIMEOUT, read_fut)
        .await
        .map_err(|_| Error::sdk("tcp_timeout", "Client did not finish request within 15s"))??;
    Ok(buf)
}

async fn write_json_line(socket: &mut TcpStream, val: &Value) -> Result<()> {
    let mut bytes = serde_json::to_vec(val)?;
    bytes.push(b'\n');
    socket
        .write_all(&bytes)
        .await
        .map_err(|e| Error::sdk("tcp_write", e.to_string()))?;
    socket
        .flush()
        .await
        .map_err(|e| Error::sdk("tcp_flush", e.to_string()))?;
    Ok(())
}

async fn write_json_error(socket: &mut TcpStream, id: &str, code: i32, msg: &str) -> Result<()> {
    let resp = json!({
        "id": id,
        "error": { "code": code, "message": msg }
    });
    write_json_line(socket, &resp).await
}
