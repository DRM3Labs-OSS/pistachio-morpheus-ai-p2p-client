//! Timed provider probe (canary). Single init + prompt round-trip with per-stage
//! timing. The ECIES rekey-and-retry path lives in `retry`.

mod retry;

use crate::error::Error;
use std::time::Instant;

use crate::provider::client::{ProbeTimedResult, ProviderClient};

impl ProviderClient {
    pub async fn probe_timed(
        &self,
        provider_address: &str,
        user_address: &str,
        session_id: &str,
        bid_id: &str,
        stake: &str,
        request: &serde_json::Value,
    ) -> ProbeTimedResult {
        let endpoint = match self.get_endpoint(provider_address).await {
            Some(ep) => ep,
            None => {
                return ProbeTimedResult {
                    init_ms: None,
                    prompt_ms: None,
                    response: Err(Error::sdk(
                        "no_endpoint",
                        format!("No endpoint for provider {}", provider_address),
                    )),
                };
            }
        };

        let url = if endpoint.starts_with("http") {
            endpoint
        } else {
            format!("http://{}", endpoint)
        };

        let init_start = Instant::now();
        let init_lock = self.get_init_lock(session_id).await;
        let _init_guard = init_lock.lock().await;

        let init_request =
            match self
                .mor_rpc
                .session_request_full(user_address, stake, bid_id, "probe-1")
            {
                Ok(r) => r,
                Err(e) => {
                    return ProbeTimedResult {
                        init_ms: Some(init_start.elapsed().as_millis() as u64),
                        prompt_ms: None,
                        response: Err(e),
                    };
                }
            };

        let probe_ctx = crate::morrpc::TcpContext {
            session_id: Some(session_id.to_string()),
            bid_id: Some(bid_id.to_string()),
            ..Default::default()
        };
        let init_response = match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            self.mor_rpc
                .send_with_context(&url, &init_request, &probe_ctx),
        )
        .await
        {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => {
                return ProbeTimedResult {
                    init_ms: Some(init_start.elapsed().as_millis() as u64),
                    prompt_ms: None,
                    response: Err(e),
                };
            }
            Err(_) => {
                return ProbeTimedResult {
                    init_ms: Some(init_start.elapsed().as_millis() as u64),
                    prompt_ms: None,
                    response: Err(Error::sdk(
                        "provider_timeout",
                        format!("session.request timed out after 10s to {}", &url),
                    )),
                };
            }
        };

        let init_ms = init_start.elapsed().as_millis() as u64;

        if let Some(error) = &init_response.error {
            return ProbeTimedResult {
                init_ms: Some(init_ms),
                prompt_ms: None,
                response: Err(Error::sdk(
                    "session_request",
                    format!("session.request failed: {}", error.message),
                )),
            };
        }

        if let Some(result) = &init_response.result {
            let pub_key = result
                .get("message")
                .or_else(|| result.get("pub_key"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !pub_key.is_empty() {
                let mut keys = self.provider_pubkeys.write().await;
                keys.insert(session_id.to_string(), pub_key.to_string());
            }
        }

        drop(_init_guard);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        let prompt_start = Instant::now();
        let request_id = uuid::Uuid::new_v4().to_string();
        let prompt_message =
            match self
                .mor_rpc
                .session_prompt_request(session_id, request, &request_id)
            {
                Ok(m) => m,
                Err(e) => {
                    return ProbeTimedResult {
                        init_ms: Some(init_ms),
                        prompt_ms: Some(prompt_start.elapsed().as_millis() as u64),
                        response: Err(e),
                    };
                }
            };

        let prompt_response = match self
            .mor_rpc
            .send_with_context(&url, &prompt_message, &probe_ctx)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return ProbeTimedResult {
                    init_ms: Some(init_ms),
                    prompt_ms: Some(prompt_start.elapsed().as_millis() as u64),
                    response: Err(e),
                };
            }
        };

        let prompt_ms = prompt_start.elapsed().as_millis() as u64;

        if let Some(error) = &prompt_response.error {
            let msg = &error.message;
            let is_ecies = msg.len() > 100
                && msg.starts_with("04")
                && msg.chars().all(|c| c.is_ascii_hexdigit());

            if is_ecies {
                if let Ok(decrypted) = self.mor_rpc.decrypt(msg) {
                    if let Ok(s) = String::from_utf8(decrypted) {
                        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&s) {
                            return ProbeTimedResult {
                                init_ms: Some(init_ms),
                                prompt_ms: Some(prompt_start.elapsed().as_millis() as u64),
                                response: Ok(parsed),
                            };
                        }
                    }
                }

                if let Some(parsed) = self
                    .probe_ecies_rekey(
                        &url,
                        user_address,
                        stake,
                        bid_id,
                        session_id,
                        request,
                        &probe_ctx,
                    )
                    .await
                {
                    return ProbeTimedResult {
                        init_ms: Some(init_ms),
                        prompt_ms: Some(prompt_start.elapsed().as_millis() as u64),
                        response: Ok(parsed),
                    };
                }

                return ProbeTimedResult {
                    init_ms: Some(init_ms),
                    prompt_ms: Some(prompt_start.elapsed().as_millis() as u64),
                    response: Err(Error::sdk(
                        "ecies_encrypted",
                        "Provider returned ECIES encrypted response. Key exchange retry also failed.",
                    )),
                };
            }

            return ProbeTimedResult {
                init_ms: Some(init_ms),
                prompt_ms: Some(prompt_ms),
                response: Err(Error::sdk(
                    "provider",
                    format!("[provider] RPC error: {}", msg),
                )),
            };
        }

        let result = match prompt_response.result {
            Some(r) => r,
            None => {
                return ProbeTimedResult {
                    init_ms: Some(init_ms),
                    prompt_ms: Some(prompt_ms),
                    response: Err(Error::sdk("no_result", "Provider returned no result")),
                };
            }
        };
        let message_value = match result.get("message") {
            Some(v) => v,
            None => {
                return ProbeTimedResult {
                    init_ms: Some(init_ms),
                    prompt_ms: Some(prompt_ms),
                    response: Err(Error::sdk("no_message", "Missing message field")),
                };
            }
        };
        let message_str = match message_value.as_str() {
            Some(s) => s,
            None => {
                return ProbeTimedResult {
                    init_ms: Some(init_ms),
                    prompt_ms: Some(prompt_ms),
                    response: Err(Error::sdk("no_message", "Message not a string")),
                };
            }
        };

        ProbeTimedResult {
            init_ms: Some(init_ms),
            prompt_ms: Some(prompt_ms),
            response: Ok(self.decode_probe_message(message_str)),
        }
    }
}
