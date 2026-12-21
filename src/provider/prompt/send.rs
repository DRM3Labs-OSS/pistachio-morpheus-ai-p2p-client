use crate::error::{Error, Result};

use crate::provider::client::ProviderClient;

impl ProviderClient {
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn initiate_and_prompt_inner(
        &self,
        provider_address: &str,
        user_address: &str,
        session_id: &str,
        bid_id: &str,
        stake: &str,
        request: &serde_json::Value,
        use_init_lock: bool,
    ) -> Result<serde_json::Value> {
        let endpoint = self.get_endpoint(provider_address).await.ok_or_else(|| {
            Error::sdk(
                "no_endpoint",
                format!("No endpoint for provider {}", provider_address),
            )
        })?;

        let url = if endpoint.starts_with("http") {
            endpoint
        } else {
            format!("http://{}", endpoint)
        };

        let has_pubkey = {
            let keys = self.provider_pubkeys.read().await;
            keys.contains_key(session_id)
        };

        if !has_pubkey {
            let _init_guard = if use_init_lock {
                let lock = self.get_init_lock(session_id).await;
                Some(lock.lock_owned().await)
            } else {
                None
            };

            let still_needs_init = {
                let keys = self.provider_pubkeys.read().await;
                !keys.contains_key(session_id)
            };

            if still_needs_init {
                tracing::info!(
                    "Initializing session {} with provider at {}",
                    &session_id[..session_id.len().min(12)],
                    &url
                );

                let init_request =
                    self.mor_rpc
                        .session_request_full(user_address, stake, bid_id, "init-1")?;
                let init_ctx = crate::morrpc::TcpContext {
                    session_id: Some(session_id.to_string()),
                    bid_id: Some(bid_id.to_string()),
                    ..Default::default()
                };
                let init_response = match tokio::time::timeout(
                    std::time::Duration::from_secs(10),
                    self.mor_rpc
                        .send_with_context(&url, &init_request, &init_ctx),
                )
                .await
                {
                    Ok(r) => r?,
                    Err(_) => {
                        return Err(Error::sdk(
                            "provider_timeout",
                            format!("session.request timed out after 10s to {}", &url),
                        ))
                    }
                };

                if let Some(error) = &init_response.error {
                    return Err(Error::sdk(
                        "session_request",
                        format!("session.request failed: {}", error.message),
                    ));
                }

                let result = init_response
                    .result
                    .ok_or_else(|| Error::sdk("no_result", "session.request returned no result"))?;
                let pub_key = result
                    .get("message")
                    .or_else(|| result.get("pub_key"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !pub_key.is_empty() {
                    let mut keys = self.provider_pubkeys.write().await;
                    keys.insert(session_id.to_string(), pub_key.to_string());
                }

                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        } else {
            tracing::debug!(
                "Session {} already initialized, sending prompt directly",
                &session_id[..session_id.len().min(12)]
            );
        }

        let request_id = uuid::Uuid::new_v4().to_string();
        let prompt_message =
            self.mor_rpc
                .session_prompt_request(session_id, request, &request_id)?;
        let prompt_ctx = crate::morrpc::TcpContext {
            session_id: Some(session_id.to_string()),
            bid_id: Some(bid_id.to_string()),
            ..Default::default()
        };
        let prompt_response = self
            .mor_rpc
            .send_with_context(&url, &prompt_message, &prompt_ctx)
            .await?;

        if let Some(error) = &prompt_response.error {
            let msg = &error.message;
            let is_ecies = msg.len() > 100
                && msg.starts_with("04")
                && msg.chars().all(|c| c.is_ascii_hexdigit());

            if is_ecies {
                if let Ok(decrypted) = self.mor_rpc.decrypt(msg) {
                    if let Ok(s) = String::from_utf8(decrypted) {
                        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&s) {
                            return Ok(parsed);
                        }
                    }
                }

                tracing::warn!(
                    "ECIES encrypted response on first attempt ({}... {} bytes). Retrying with fresh key exchange.",
                    &msg[..20.min(msg.len())],
                    msg.len()
                );

                let retry_init =
                    self.mor_rpc
                        .session_request_full(user_address, stake, bid_id, "retry-1")?;
                let retry_ctx = crate::morrpc::TcpContext {
                    session_id: Some(session_id.to_string()),
                    bid_id: Some(bid_id.to_string()),
                    ..Default::default()
                };
                if let Ok(retry_init_resp) = self
                    .mor_rpc
                    .send_with_context(&url, &retry_init, &retry_ctx)
                    .await
                {
                    if retry_init_resp.error.is_none() {
                        tokio::time::sleep(std::time::Duration::from_millis(300)).await;

                        let retry_id = uuid::Uuid::new_v4().to_string();
                        if let Ok(retry_msg) = self
                            .mor_rpc
                            .session_prompt_request(session_id, request, &retry_id)
                        {
                            if let Ok(retry_resp) = self
                                .mor_rpc
                                .send_with_context(&url, &retry_msg, &retry_ctx)
                                .await
                            {
                                if retry_resp.error.is_none() {
                                    if let Some(result) = &retry_resp.result {
                                        if let Some(message_str) =
                                            result.get("message").and_then(|v| v.as_str())
                                        {
                                            if let Ok(parsed) =
                                                serde_json::from_str::<serde_json::Value>(
                                                    message_str,
                                                )
                                            {
                                                tracing::info!("ECIES retry succeeded. User never saw the error.");
                                                return Ok(parsed);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                tracing::error!(
                    "ECIES retry failed. Provider consistently returns encrypted responses. \
                     This is a provider-side key exchange issue, not a Pistachio bug. \
                     Session: {}, Provider: {}",
                    &session_id[..12.min(session_id.len())],
                    &provider_address[..12.min(provider_address.len())]
                );
            }

            return Err(Error::sdk(
                "provider",
                format!("[provider] RPC error: {}", msg),
            ));
        }

        let result = prompt_response
            .result
            .ok_or_else(|| Error::sdk("no_result", "Provider returned no result"))?;
        let message_value = result
            .get("message")
            .ok_or_else(|| Error::sdk("no_message", "Missing message field"))?;
        let message_str = message_value
            .as_str()
            .ok_or_else(|| Error::sdk("no_message", "Message not a string"))?;

        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(message_str) {
            return Ok(parsed);
        }
        if message_str.len() > 100
            && (message_str.starts_with("0x") || message_str.chars().all(|c| c.is_ascii_hexdigit()))
        {
            tracing::warn!(
                "Result contains encrypted hex ({} chars), attempting ECIES decrypt",
                message_str.len()
            );
            match self.mor_rpc.decrypt(message_str) {
                Ok(decrypted) => match String::from_utf8(decrypted) {
                    Ok(s) => {
                        tracing::info!("ECIES decrypt succeeded: {}", &s[..s.len().min(200)]);
                        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&s) {
                            return Ok(parsed);
                        }
                        tracing::warn!("Decrypted content is not valid JSON");
                    }
                    Err(e) => tracing::warn!("Decrypted bytes not UTF-8: {}", e),
                },
                Err(e) => tracing::warn!("ECIES decrypt failed: {}", e),
            }
        }
        Ok(serde_json::json!({"message": message_str}))
    }
}
