use crate::error::{Error, Result};

use crate::morrpc::protocol::TcpContext;
use crate::morrpc::types::*;
use crate::morrpc::MorRpc;

impl MorRpc {
    pub async fn send(&self, provider_url: &str, message: &RpcMessage) -> Result<RpcResponse> {
        self.send_with_context(provider_url, message, &TcpContext::default())
            .await
    }

    pub async fn send_with_context(
        &self,
        provider_url: &str,
        message: &RpcMessage,
        ctx: &TcpContext,
    ) -> Result<RpcResponse> {
        use tokio::io::{AsyncWriteExt, BufReader};
        use tokio::time::{timeout, Duration, Instant};

        use crate::tcp_log::{self, ErrorClass, ResponseType, TcpLogEntry};

        let t_start = Instant::now();

        let addr = provider_url
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .trim_end_matches('/');

        let endpoint = addr.to_string();
        let method = message.method.clone();

        tracing::info!(category = "protocol", method = %method, address = %addr, "TCP connecting to provider at {}", addr);
        let t_connect_start = Instant::now();
        let timeout_msg = format!("Provider at {} is not responding (TCP connect timeout after 10s). The provider may be offline.", addr);
        let stream = super::framing::connect(
            addr,
            &endpoint,
            &method,
            ctx,
            t_start,
            t_connect_start,
            &timeout_msg,
        )
        .await?;
        let connect_ms = t_connect_start.elapsed().as_millis() as u64;
        tracing::info!(category = "protocol", method = %method, address = %addr, connect_ms = connect_ms, "TCP connected to {} ({}ms, keepalive=10s)", addr, connect_ms);

        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);

        let msg_json = message.to_json();
        let request_bytes = msg_json.len() + 1;
        tracing::info!(category = "protocol", method = %method, address = %addr, bytes = request_bytes, "Sending {} to {} ({} bytes)", method, addr, request_bytes);
        tracing::debug!(category = "protocol", method = %method, "→ {}", msg_json);

        let t_write_start = Instant::now();
        writer
            .write_all(format!("{}\n", msg_json).as_bytes())
            .await
            .map_err(|e| Error::sdk("tcp_write", format!("[pistachio] TCP write failed: {}", e)))?;
        writer
            .flush()
            .await
            .map_err(|e| Error::sdk("tcp_flush", format!("[pistachio] TCP flush failed: {}", e)))?;
        writer.shutdown().await.map_err(|e| {
            Error::sdk(
                "tcp_shutdown",
                format!("[pistachio] TCP shutdown failed: {}", e),
            )
        })?;
        let write_ms = t_write_start.elapsed().as_millis() as u64;
        tracing::info!(category = "protocol", method = %method, write_ms = write_ms, "Write complete ({}ms), waiting for response", write_ms);

        use tokio::io::AsyncReadExt;
        let mut buf = Vec::with_capacity(65536);
        let mut tmp = [0u8; 65536];
        let t_read_start = Instant::now();
        let json_read = async {
            loop {
                let n = reader.read(&mut tmp).await.map_err(|e| {
                    Error::sdk("tcp_read", format!("[pistachio] TCP read failed: {}", e))
                })?;
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
                // 64 MB ceiling so large base64-encoded images / short videos encrypted
                // into ECIES hex frames transfer without artificial truncation.
                if buf.len() > 67_108_864 {
                    return Err(Error::sdk("rpc_too_large", "Response > 64MB"));
                }
                let ends_complete = buf
                    .iter()
                    .rev()
                    .find(|b| !b.is_ascii_whitespace())
                    .map(|&b| b == b'}')
                    .unwrap_or(false);
                if ends_complete && serde_json::from_slice::<serde_json::Value>(&buf).is_ok() {
                    break;
                }
            }
            Ok::<(), Error>(())
        };
        let read_result = timeout(Duration::from_secs(120), json_read).await;
        let read_ms = t_read_start.elapsed().as_millis() as u64;
        let total_ms = t_start.elapsed().as_millis() as u64;

        if let Err(_) = read_result {
            let err_msg = format!(
                "[pistachio] Provider at {} did not respond within 120s",
                addr
            );
            tcp_log::record(TcpLogEntry {
                ts: tcp_log::now_ms(),
                method: method.clone(),
                endpoint: endpoint.clone(),
                session_id: None,
                bid_id: None,
                model_id: None,
                connect_ms,
                write_ms,
                read_ms,
                total_ms,
                request_bytes,
                response_bytes: 0,
                request_head: Some(tcp_log::truncate_payload(msg_json.as_bytes())),
                response_head: None,
                ok: false,
                response_type: ResponseType::Timeout,
                error: Some(err_msg.clone()),
                error_class: Some(ErrorClass::ReadTimeout),
            });
            return Err(Error::sdk("provider_timeout", err_msg));
        }
        read_result.unwrap()?;

        if buf.is_empty() {
            let err_msg = "[pistachio] Provider returned empty response".to_string();
            tcp_log::record(TcpLogEntry {
                ts: tcp_log::now_ms(),
                method: method.clone(),
                endpoint: endpoint.clone(),
                session_id: None,
                bid_id: None,
                model_id: None,
                connect_ms,
                write_ms,
                read_ms,
                total_ms,
                request_bytes,
                response_bytes: 0,
                request_head: Some(tcp_log::truncate_payload(msg_json.as_bytes())),
                response_head: None,
                ok: false,
                response_type: ResponseType::Empty,
                error: Some(err_msg.clone()),
                error_class: Some(ErrorClass::EmptyResponse),
            });
            return Err(Error::sdk("tcp_read", err_msg));
        }

        let response_bytes = buf.len();
        let response_str = String::from_utf8_lossy(&buf);
        tracing::info!(
            category = "protocol",
            method = %method,
            address = %addr,
            response_bytes = response_bytes,
            read_ms = read_ms,
            total_ms = total_ms,
            "← {} ({} bytes, {}ms read, {}ms total)",
            &response_str[..response_str.len().min(200)],
            response_bytes,
            read_ms,
            total_ms
        );

        let rpc_response: RpcResponse = match serde_json::from_slice(&buf) {
            Ok(r) => r,
            Err(e) => {
                let err_msg = format!(
                    "[pistachio] Parse response failed: {} (raw: {:?})",
                    e,
                    &response_str[..response_str.len().min(200)]
                );
                tcp_log::record(TcpLogEntry {
                    ts: tcp_log::now_ms(),
                    method: method.clone(),
                    endpoint: endpoint.clone(),
                    session_id: ctx.session_id.clone(),
                    bid_id: ctx.bid_id.clone(),
                    model_id: ctx.model_id.clone(),
                    connect_ms,
                    write_ms,
                    read_ms,
                    total_ms,
                    request_bytes,
                    response_bytes,
                    request_head: Some(tcp_log::truncate_payload(msg_json.as_bytes())),
                    response_head: Some(tcp_log::truncate_payload(&buf)),
                    ok: false,
                    response_type: ResponseType::Error,
                    error: Some(err_msg.clone()),
                    error_class: Some(ErrorClass::ParseError),
                });
                return Err(Error::sdk("parse_response", err_msg));
            }
        };

        if let Some(error) = &rpc_response.error {
            let msg = &error.message;
            if msg.len() > 100
                && msg.starts_with("04")
                && msg.chars().all(|c| c.is_ascii_hexdigit())
            {
                tracing::info!(
                    "Provider returned ECIES-encrypted data in error field ({} hex chars), passing to caller",
                    msg.len()
                );
                tcp_log::record(TcpLogEntry {
                    ts: tcp_log::now_ms(),
                    method: method.clone(),
                    endpoint: endpoint.clone(),
                    session_id: ctx.session_id.clone(),
                    bid_id: ctx.bid_id.clone(),
                    model_id: ctx.model_id.clone(),
                    connect_ms,
                    write_ms,
                    read_ms,
                    total_ms,
                    request_bytes,
                    response_bytes,
                    request_head: Some(tcp_log::truncate_payload(msg_json.as_bytes())),
                    response_head: Some(format!("[ECIES {} hex chars]", msg.len())),
                    ok: true,
                    response_type: ResponseType::EciesEncrypted,
                    error: None,
                    error_class: None,
                });
                return Ok(rpc_response);
            }

            let error_class = ErrorClass::classify(msg);
            tracing::warn!(
                category = "protocol",
                method = %method,
                address = %addr,
                error_class = ?error_class,
                "Provider error: {} [class={:?}]",
                msg,
                error_class
            );
            tcp_log::record(TcpLogEntry {
                ts: tcp_log::now_ms(),
                method: method.clone(),
                endpoint: endpoint.clone(),
                session_id: None,
                bid_id: None,
                model_id: None,
                connect_ms,
                write_ms,
                read_ms,
                total_ms,
                request_bytes,
                response_bytes,
                request_head: Some(tcp_log::truncate_payload(msg_json.as_bytes())),
                response_head: Some(tcp_log::truncate_payload(&buf)),
                ok: false,
                response_type: ResponseType::Error,
                error: Some(msg.clone()),
                error_class: Some(error_class),
            });
            return Err(Error::provider_http(
                "provider",
                error.code as u16,
                format!("[provider] RPC error: {}", error.message),
            ));
        }

        let response_type = if method == "session.request" {
            ResponseType::Approval
        } else if method == "session.report" {
            ResponseType::ProviderReport
        } else {
            ResponseType::PlainJson
        };

        tcp_log::record(TcpLogEntry {
            ts: tcp_log::now_ms(),
            method: method.clone(),
            endpoint: endpoint.clone(),
            session_id: None,
            bid_id: None,
            model_id: None,
            connect_ms,
            write_ms,
            read_ms,
            total_ms,
            request_bytes,
            response_bytes,
            request_head: Some(tcp_log::truncate_payload(msg_json.as_bytes())),
            response_head: Some(tcp_log::truncate_payload(&buf)),
            ok: true,
            response_type,
            error: None,
            error_class: None,
        });

        Ok(rpc_response)
    }
}
