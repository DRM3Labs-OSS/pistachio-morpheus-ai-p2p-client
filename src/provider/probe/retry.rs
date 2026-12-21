use crate::provider::client::ProviderClient;

impl ProviderClient {
    /// Re-run the session.request key exchange and re-send the prompt once, after
    /// the provider returned an ECIES-encrypted response on the first attempt.
    ///
    /// Returns the parsed JSON response if the rekey + retry succeeds, otherwise
    /// `None` (caller maps that to an `ecies_encrypted` error).
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn probe_ecies_rekey(
        &self,
        url: &str,
        user_address: &str,
        stake: &str,
        bid_id: &str,
        session_id: &str,
        request: &serde_json::Value,
        probe_ctx: &crate::morrpc::TcpContext,
    ) -> Option<serde_json::Value> {
        let retry_init = self
            .mor_rpc
            .session_request_full(user_address, stake, bid_id, "probe-retry")
            .ok()?;

        let retry_init_resp = self
            .mor_rpc
            .send_with_context(url, &retry_init, probe_ctx)
            .await
            .ok()?;
        if retry_init_resp.error.is_some() {
            return None;
        }

        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let retry_id = uuid::Uuid::new_v4().to_string();
        let retry_msg = self
            .mor_rpc
            .session_prompt_request(session_id, request, &retry_id)
            .ok()?;
        let retry_resp = self
            .mor_rpc
            .send_with_context(url, &retry_msg, probe_ctx)
            .await
            .ok()?;
        if retry_resp.error.is_some() {
            return None;
        }
        let result = retry_resp.result.as_ref()?;
        let msg_str = result.get("message").and_then(|v| v.as_str())?;
        serde_json::from_str::<serde_json::Value>(msg_str).ok()
    }

    /// Decode a successful provider prompt message: plain JSON, ECIES-encrypted
    /// hex (decrypt then JSON), or fall back to wrapping the raw string.
    pub(super) fn decode_probe_message(&self, message_str: &str) -> serde_json::Value {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(message_str) {
            return parsed;
        }
        if message_str.len() > 100
            && (message_str.starts_with("0x") || message_str.chars().all(|c| c.is_ascii_hexdigit()))
        {
            if let Ok(decrypted) = self.mor_rpc.decrypt(message_str) {
                if let Ok(s) = String::from_utf8(decrypted) {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&s) {
                        return parsed;
                    }
                }
            }
        }
        serde_json::json!({ "message": message_str })
    }
}
