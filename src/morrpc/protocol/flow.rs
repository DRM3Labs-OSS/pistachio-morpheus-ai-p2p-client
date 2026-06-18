use crate::error::{Error, Result};

use super::TcpContext;
use crate::morrpc::types::*;
use crate::morrpc::MorRpc;

impl MorRpc {
    pub async fn initiate_and_prompt(
        &self,
        provider_url: &str,
        user_address: &str,
        session_id: &str,
        bid_id: &str,
        spend: &str,
        prompt: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let init_request = self.session_request_full(user_address, spend, bid_id, "init-1")?;
        tracing::debug!(
            "session.request prepared ({} bytes)",
            init_request.params_json.len()
        );

        let init_response = self.send(provider_url, &init_request).await?;

        if let Some(error) = &init_response.error {
            return Err(Error::sdk(
                "session_request",
                format!(
                    "session.request failed: {} (code {})",
                    error.message, error.code
                ),
            ));
        }

        let result = init_response
            .result
            .ok_or_else(|| Error::sdk("no_result", "session.request returned no result"))?;

        let init_res: SessionInitRes = serde_json::from_value(result.clone()).map_err(|e| {
            Error::sdk(
                "parse_response",
                format!(
                    "Failed to parse session.request response: {} (raw: {:?})",
                    e, result
                ),
            )
        })?;

        let provider_pubkey = &init_res.pub_key;
        if provider_pubkey.is_empty() {
            return Err(Error::sdk(
                "no_pubkey",
                "Provider did not return pubkey in session.request response",
            ));
        }

        tracing::info!(
            "session.request succeeded, got provider pubkey ({} chars)",
            provider_pubkey.len()
        );

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        self.prompt(provider_url, session_id, prompt).await
    }

    pub async fn prompt_encrypted(
        &self,
        provider_url: &str,
        session_id: &str,
        prompt: &serde_json::Value,
        provider_pubkey: &str,
    ) -> Result<serde_json::Value> {
        let request_id = uuid::Uuid::new_v4().to_string();
        let message = self.session_prompt_request_encrypted(
            session_id,
            prompt,
            &request_id,
            provider_pubkey,
        )?;

        let response = self.send(provider_url, &message).await?;

        if let Some(error) = &response.error {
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
                        if let Ok(parsed) =
                            serde_json::from_str::<serde_json::Value>(&decrypted_str)
                        {
                            return Ok(parsed);
                        }
                    }
                }
            }
            return Err(Error::sdk(
                "provider_rpc",
                format!("RPC error: {}", error.message),
            ));
        }

        let result = response
            .result
            .ok_or_else(|| Error::sdk("no_result", "Provider returned no result"))?;

        let encrypted_message = result
            .get("message")
            .and_then(|v| v.as_str())
            .ok_or_else(|| Error::sdk("no_message", "Provider response missing message field"))?;

        let decrypted = self.decrypt(encrypted_message)?;
        let decrypted_str = String::from_utf8(decrypted)
            .map_err(|e| Error::sdk("decrypt", format!("Decrypted message not UTF-8: {}", e)))?;

        tracing::debug!("Decrypted response: {}", decrypted_str);

        serde_json::from_str(&decrypted_str).map_err(|e| {
            Error::sdk(
                "parse_response",
                format!("Failed to parse decrypted response: {}", e),
            )
        })
    }

    pub async fn prompt(
        &self,
        provider_url: &str,
        session_id: &str,
        prompt: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let request_id = uuid::Uuid::new_v4().to_string();
        let message = self.session_prompt_request(session_id, prompt, &request_id)?;

        let ctx = TcpContext {
            session_id: Some(session_id.to_string()),
            ..Default::default()
        };
        let response = self.send_with_context(provider_url, &message, &ctx).await?;

        let result = response
            .result
            .ok_or_else(|| Error::sdk("no_result", "Provider returned no result"))?;

        let message_value = result
            .get("message")
            .ok_or_else(|| Error::sdk("no_message", "Provider response missing message field"))?;

        let message_str = message_value
            .as_str()
            .ok_or_else(|| Error::sdk("no_message", "Provider message field is not a string"))?;

        self.parse_response_message(message_str)
    }
}
