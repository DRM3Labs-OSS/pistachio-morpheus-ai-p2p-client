use crate::error::{Error, Result};

use super::types::*;
use super::MorRpc;

impl MorRpc {
    pub async fn initiate_and_prompt_persistent(
        &self,
        provider_url: &str,
        user_address: &str,
        session_id: &str,
        bid_id: &str,
        spend: &str,
        prompt: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        use tokio::io::{AsyncWriteExt, BufReader};
        use tokio::net::TcpStream;
        use tokio::time::{timeout, Duration};

        let addr = provider_url
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .trim_end_matches('/');

        tracing::info!(category = "protocol", method = "session.request", address = %addr, "TCP connecting to {}", addr);
        let stream = match timeout(Duration::from_secs(10), TcpStream::connect(addr)).await {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => {
                return Err(Error::sdk(
                    "tcp_connect",
                    format!("TCP connect failed to {}: {}", addr, e),
                ));
            }
            Err(_) => {
                return Err(Error::sdk(
                    "provider_timeout",
                    format!("Provider at {} is not responding (TCP connect timeout after 10s). The provider may be offline.", addr),
                ));
            }
        };
        let sock_ref = socket2::SockRef::from(&stream);
        let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(10));
        let _ = sock_ref.set_tcp_keepalive(&ka);
        tracing::info!(category = "protocol", method = "session.request", address = %addr, "TCP connected to {} (keepalive=10s)", addr);

        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);

        let init_request = self.session_request_full(user_address, spend, bid_id, "init-1")?;
        let init_json = init_request.to_json();
        tracing::info!(
            category = "protocol",
            method = "session.request",
            bytes = init_json.len(),
            "Sending session.request ({} bytes)",
            init_json.len()
        );
        writer
            .write_all(format!("{}\n", init_json).as_bytes())
            .await
            .map_err(|e| Error::sdk("tcp_write", format!("TCP write failed: {}", e)))?;
        writer
            .flush()
            .await
            .map_err(|e| Error::sdk("tcp_flush", format!("TCP flush failed: {}", e)))?;

        use tokio::io::AsyncReadExt;
        let mut init_buf = Vec::with_capacity(4096);
        let mut init_tmp = [0u8; 1024];
        let init_read = async {
            loop {
                let n = reader
                    .read(&mut init_tmp)
                    .await
                    .map_err(|e| Error::sdk("tcp_read", format!("TCP read failed: {}", e)))?;
                if n == 0 {
                    break;
                }
                init_buf.extend_from_slice(&init_tmp[..n]);
                if init_buf.len() > 1_048_576 {
                    return Err(Error::sdk("rpc_too_large", "Response > 1MB"));
                }
                if serde_json::from_slice::<serde_json::Value>(&init_buf).is_ok() {
                    break;
                }
            }
            Ok::<(), Error>(())
        };
        timeout(Duration::from_secs(60), init_read)
            .await
            .map_err(|_| Error::sdk("provider_timeout", "session.request timeout after 60s"))??;
        if init_buf.is_empty() {
            return Err(Error::sdk(
                "tcp_read",
                "Failed to read session.request response",
            ));
        }
        tracing::info!(
            category = "protocol",
            method = "session.request",
            bytes = init_buf.len(),
            "session.request response received ({} bytes)",
            init_buf.len()
        );

        let init_response: RpcResponse = serde_json::from_slice(&init_buf).map_err(|e| {
            Error::sdk(
                "parse_response",
                format!("Failed to parse session.request response: {}", e),
            )
        })?;

        if let Some(error) = &init_response.error {
            return Err(Error::sdk(
                "session_request",
                format!("session.request failed: {}", error.message),
            ));
        }

        let result = init_response
            .result
            .ok_or_else(|| Error::sdk("no_result", "session.request returned no result"))?;

        let init_res: SessionInitRes = serde_json::from_value(result.clone()).map_err(|e| {
            Error::sdk(
                "parse_response",
                format!("Failed to parse init response: {}", e),
            )
        })?;

        if init_res.pub_key.is_empty() {
            return Err(Error::sdk("no_pubkey", "Provider did not return pubkey"));
        }

        let provider_pubkey = &init_res.pub_key;
        tracing::info!(
            "session.request succeeded (persistent), got provider pubkey ({} chars)",
            provider_pubkey.len()
        );

        tokio::time::sleep(Duration::from_millis(200)).await;

        let request_id = uuid::Uuid::new_v4().to_string();
        tracing::info!(
            "Using session_id={} for prompt",
            &session_id[..20.min(session_id.len())]
        );
        let prompt_message = self.session_prompt_request(session_id, prompt, &request_id)?;
        tracing::info!("Sending unencrypted prompt (per Go protocol)");
        let prompt_json = prompt_message.to_json();
        tracing::info!(
            "Sending session.prompt (persistent, {} bytes)",
            prompt_json.len()
        );
        writer
            .write_all(format!("{}\n", prompt_json).as_bytes())
            .await
            .map_err(|e| Error::sdk("tcp_write", format!("TCP write failed: {}", e)))?;
        writer
            .flush()
            .await
            .map_err(|e| Error::sdk("tcp_flush", format!("TCP flush failed: {}", e)))?;

        tracing::info!("Waiting for prompt response (persistent, 60s timeout)...");

        let mut prompt_buf = Vec::with_capacity(4096);
        let mut prompt_tmp = [0u8; 1024];
        let prompt_read = async {
            loop {
                let n = reader
                    .read(&mut prompt_tmp)
                    .await
                    .map_err(|e| Error::sdk("tcp_read", format!("TCP read failed: {}", e)))?;
                if n == 0 {
                    break;
                }
                prompt_buf.extend_from_slice(&prompt_tmp[..n]);
                if prompt_buf.len() > 10_485_760 {
                    return Err(Error::sdk("rpc_too_large", "Response > 10MB"));
                }
                if serde_json::from_slice::<serde_json::Value>(&prompt_buf).is_ok() {
                    break;
                }
            }
            Ok::<(), Error>(())
        };
        timeout(Duration::from_secs(90), prompt_read)
            .await
            .map_err(|_| Error::sdk("provider_timeout", "Provider did not respond within 90s"))??;
        if prompt_buf.is_empty() {
            return Err(Error::sdk(
                "tcp_read",
                "Provider returned empty response to prompt",
            ));
        }
        tracing::debug!("Prompt response ({} bytes)", prompt_buf.len());

        let prompt_response: RpcResponse = serde_json::from_slice(&prompt_buf).map_err(|e| {
            Error::sdk(
                "parse_response",
                format!("Failed to parse prompt response: {}", e),
            )
        })?;

        if let Some(error) = &prompt_response.error {
            let msg = &error.message;
            if msg.len() > 100
                && msg.starts_with("04")
                && msg.chars().all(|c| c.is_ascii_hexdigit())
            {
                tracing::warn!(
                    "Provider returned encrypted data in error field, attempting decrypt"
                );
                if let Ok(decrypted) = self.decrypt(msg) {
                    if let Ok(decrypted_str) = String::from_utf8(decrypted) {
                        tracing::debug!(
                            "Decrypted error message: {}",
                            &decrypted_str[..100.min(decrypted_str.len())]
                        );
                        if let Ok(parsed) =
                            serde_json::from_str::<serde_json::Value>(&decrypted_str)
                        {
                            return Ok(parsed);
                        }
                    }
                }
            }
            return Err(Error::provider_http(
                "provider",
                error.code as u16,
                format!("RPC error: {}", error.message),
            ));
        }

        let result = prompt_response
            .result
            .ok_or_else(|| Error::sdk("no_result", "Provider returned no result for prompt"))?;

        let message_value = result
            .get("message")
            .ok_or_else(|| Error::sdk("no_message", "Provider response missing message field"))?;

        let message_str = message_value
            .as_str()
            .ok_or_else(|| Error::sdk("no_message", "Provider message field is not a string"))?;

        Self::parse_response_message(self, message_str)
    }
}
