use crate::error::{Error, Result};

use crate::provider::client::ProviderClient;

impl ProviderClient {
    /// Stream inference from a provider. Same session.request handshake as
    /// `initiate_and_prompt`, but uses the streaming TCP reader so tokens
    /// arrive as they're generated instead of waiting for the full response.
    pub async fn initiate_and_prompt_streaming(
        &self,
        provider_address: &str,
        user_address: &str,
        session_id: &str,
        bid_id: &str,
        stake: &str,
        request: &serde_json::Value,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<serde_json::Value>>> {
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

        // Reuse the same session init logic as the non-streaming path
        let has_pubkey = {
            let keys = self.provider_pubkeys.read().await;
            keys.contains_key(session_id)
        };

        if !has_pubkey {
            let _init_guard = {
                let lock = self.get_init_lock(session_id).await;
                Some(lock.lock_owned().await)
            };

            let still_needs_init = {
                let keys = self.provider_pubkeys.read().await;
                !keys.contains_key(session_id)
            };

            if still_needs_init {
                tracing::info!(
                    "Initializing session {} for streaming with provider at {}",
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

        self.mor_rpc
            .send_streaming(&url, &prompt_message, &prompt_ctx)
            .await
    }
}
