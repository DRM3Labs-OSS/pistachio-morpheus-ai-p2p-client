use crate::error::{Error, Result};

use crate::morrpc::protocol::TcpContext;
use crate::morrpc::types::*;
use crate::morrpc::MorRpc;

use super::framing::find_json_end;

impl MorRpc {
    /// Send a message and read the response as a stream of individually-encrypted chunks.
    ///
    /// Unlike `send_with_context`, this does NOT shut down the TCP write half — the
    /// provider keeps the connection open and sends one JSON-RPC message per generated
    /// token, each ECIES-encrypted independently. The stream ends when the provider
    /// sends a chunk whose decrypted payload is `[DONE]`.
    ///
    /// Returns a channel receiver that yields decrypted JSON chunks.
    pub async fn send_streaming(
        &self,
        provider_url: &str,
        message: &RpcMessage,
        ctx: &TcpContext,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<serde_json::Value>>> {
        use tokio::io::{AsyncWriteExt, BufReader};
        use tokio::time::{timeout, Duration, Instant};

        use crate::tcp_log::{self, ResponseType, TcpLogEntry};

        let t_start = Instant::now();

        let addr = provider_url
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .trim_end_matches('/');

        let endpoint = addr.to_string();
        let method = message.method.clone();

        tracing::info!(category = "protocol", method = %method, address = %addr, "TCP streaming connect to {}", addr);
        let t_connect_start = Instant::now();
        let timeout_msg = format!(
            "Provider at {} not responding (TCP connect timeout 10s)",
            addr
        );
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

        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);

        let msg_json = message.to_json();
        let request_bytes = msg_json.len() + 1;
        tracing::info!(category = "protocol", method = %method, address = %addr, bytes = request_bytes, "Sending streaming {} ({} bytes)", method, request_bytes);

        let t_write_start = Instant::now();
        writer
            .write_all(format!("{}\n", msg_json).as_bytes())
            .await
            .map_err(|e| Error::sdk("tcp_write", format!("TCP write failed: {}", e)))?;
        writer
            .flush()
            .await
            .map_err(|e| Error::sdk("tcp_flush", format!("TCP flush failed: {}", e)))?;
        // Shutdown write half after sending — the provider needs this signal to know
        // the request is complete. The read half stays open for streaming chunks.
        writer
            .shutdown()
            .await
            .map_err(|e| Error::sdk("tcp_shutdown", format!("TCP shutdown failed: {}", e)))?;
        let write_ms = t_write_start.elapsed().as_millis() as u64;
        tracing::info!(category = "protocol", method = %method, write_ms = write_ms, "Write complete ({}ms), reading streaming response", write_ms);

        let (tx, rx) = tokio::sync::mpsc::channel::<Result<serde_json::Value>>(64);

        let private_key = self.private_key.clone();
        let session_id = ctx.session_id.clone();
        let bid_id = ctx.bid_id.clone();
        let model_id = ctx.model_id.clone();

        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;

            let mut buf = Vec::with_capacity(65536);
            let mut tmp = [0u8; 65536];
            let mut first_chunk = true;
            let mut chunk_count: u64 = 0;
            let mut total_response_bytes: usize = 0;
            let t_read_start = Instant::now();

            let reader_result: std::result::Result<(), Error> = async {
                loop {
                    // Rolling deadlines, mirroring the Lumerin proxy-router: a
                    // generous first-chunk window (prefill on an 8K-token news
                    // prompt takes a while), then an INACTIVITY timeout per
                    // read rather than a total cap. As long as tokens flow the
                    // stream lives; 120s of mid-stream silence means the
                    // provider died. This replaces the old fixed 30s / no-cap
                    // pair: 30s killed slow prefills, and no-cap hung forever
                    // on a wedged provider.
                    let read_future = reader.read(&mut tmp);
                    let n = if first_chunk {
                        match timeout(Duration::from_secs(90), read_future).await {
                            Ok(Ok(n)) => n,
                            Ok(Err(e)) => {
                                return Err(Error::sdk("tcp_read", format!("TCP read failed: {}", e)));
                            }
                            Err(_) => {
                                return Err(Error::sdk(
                                    "provider_timeout",
                                    format!("Provider at {} did not send first streaming chunk within 90s", endpoint),
                                ));
                            }
                        }
                    } else {
                        match timeout(Duration::from_secs(120), read_future).await {
                            Ok(Ok(n)) => n,
                            Ok(Err(e)) => {
                                return Err(Error::sdk("tcp_read", format!("TCP read failed mid-stream: {}", e)));
                            }
                            Err(_) => {
                                return Err(Error::sdk(
                                    "provider_timeout",
                                    format!("Provider at {} went silent mid-stream for 120s", endpoint),
                                ));
                            }
                        }
                    };

                    if n == 0 {
                        break; // EOF — provider closed connection
                    }

                    buf.extend_from_slice(&tmp[..n]);
                    total_response_bytes += n;

                    // Try to parse complete JSON-RPC messages from the buffer.
                    // Multiple messages may arrive in a single TCP read.
                    loop {
                        // Skip leading whitespace/newlines between messages
                        let ws_count = buf.iter().take_while(|b| b.is_ascii_whitespace()).count();
                        if ws_count > 0 {
                            buf.drain(..ws_count);
                        }
                        if buf.is_empty() {
                            break;
                        }

                        // Find the end of the first complete JSON object
                        let json_end = find_json_end(&buf);
                        if json_end == 0 {
                            break; // incomplete — need more data
                        }

                        let rpc_resp = match serde_json::from_slice::<RpcResponse>(&buf[..json_end]) {
                            Ok(r) => r,
                            Err(_) => {
                                // Malformed chunk — skip it
                                buf.drain(..json_end);
                                continue;
                            }
                        };
                        buf.drain(..json_end);

                        first_chunk = false;
                        chunk_count += 1;

                        // Extract the message field from result
                        let message_hex = if let Some(ref result) = rpc_resp.result {
                            result.get("message").and_then(|v| v.as_str()).unwrap_or("")
                        } else if let Some(ref error) = rpc_resp.error {
                            &error.message
                        } else {
                            continue;
                        };

                        if message_hex.is_empty() {
                            continue;
                        }

                        // Check if this is ECIES-encrypted (hex starting with "04")
                        let is_ecies = message_hex.len() > 100
                            && message_hex.starts_with("04")
                            && message_hex.chars().all(|c| c.is_ascii_hexdigit());

                        let decrypted_str = if is_ecies {
                            let mor_rpc_tmp = MorRpc { private_key: private_key.clone() };
                            match mor_rpc_tmp.decrypt(message_hex) {
                                Ok(bytes) => match String::from_utf8(bytes) {
                                    Ok(s) => s,
                                    Err(_) => continue,
                                },
                                Err(e) => {
                                    tracing::warn!("Streaming chunk decrypt failed: {}", e);
                                    continue;
                                }
                            }
                        } else {
                            message_hex.to_string()
                        };

                        // Check for [DONE] sentinel
                        let trimmed_decrypted = decrypted_str.trim().trim_matches('"');
                        if trimmed_decrypted == "[DONE]" {
                            tracing::info!(
                                category = "protocol",
                                "Streaming complete: {} chunks, {} bytes, {}ms",
                                chunk_count,
                                total_response_bytes,
                                t_read_start.elapsed().as_millis()
                            );
                            return Ok(());
                        }

                        // Parse as JSON and send
                        match serde_json::from_str::<serde_json::Value>(&decrypted_str) {
                            Ok(chunk_json) => {
                                if tx.send(Ok(chunk_json)).await.is_err() {
                                    return Ok(()); // receiver dropped
                                }
                            }
                            Err(_) => {
                                let wrapped = serde_json::json!({"content": decrypted_str});
                                if tx.send(Ok(wrapped)).await.is_err() {
                                    return Ok(());
                                }
                            }
                        }
                    }

                    if buf.len() > 67_108_864 {
                        return Err(Error::sdk("rpc_too_large", "Streaming buffer > 64MB"));
                    }
                }

                // EOF reached — if we got data but no [DONE], the provider may not support
                // streaming and sent a single blob. Try to parse it as a complete response.
                if !buf.is_empty() && first_chunk {
                    tracing::info!("Provider sent single blob (no streaming), falling back");
                    if let Ok(rpc_resp) = serde_json::from_slice::<RpcResponse>(&buf) {
                        if let Some(result) = &rpc_resp.result {
                            if let Some(message_str) = result.get("message").and_then(|v| v.as_str()) {
                                let is_ecies = message_str.len() > 100
                                    && message_str.starts_with("04")
                                    && message_str.chars().all(|c| c.is_ascii_hexdigit());
                                let content = if is_ecies {
                                    let mor_rpc_tmp = MorRpc { private_key: private_key.clone() };
                                    match mor_rpc_tmp.decrypt(message_str) {
                                        Ok(bytes) => String::from_utf8(bytes).ok(),
                                        Err(_) => Some(message_str.to_string()),
                                    }
                                } else {
                                    Some(message_str.to_string())
                                };
                                if let Some(content) = content {
                                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&content) {
                                        let _ = tx.send(Ok(parsed)).await;
                                    }
                                }
                            }
                        }
                    }
                }

                Ok(())
            }.await;

            if let Err(e) = reader_result {
                tracing::warn!("Streaming reader error: {}", e);
                let _ = tx.send(Err(e)).await;
            }

            // Log completion
            tcp_log::record(TcpLogEntry {
                ts: tcp_log::now_ms(),
                method,
                endpoint,
                session_id,
                bid_id,
                model_id,
                connect_ms,
                write_ms,
                read_ms: t_read_start.elapsed().as_millis() as u64,
                total_ms: t_start.elapsed().as_millis() as u64,
                request_bytes,
                response_bytes: total_response_bytes,
                request_head: Some(tcp_log::truncate_payload(msg_json.as_bytes())),
                response_head: Some(format!("[streaming {} chunks]", chunk_count)),
                ok: chunk_count > 0,
                response_type: ResponseType::PlainJson,
                error: None,
                error_class: None,
            });

            drop(writer); // close the connection
        });

        Ok(rx)
    }
}
