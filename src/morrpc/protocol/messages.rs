use crate::error::{Error, Result};

use crate::morrpc::types::*;
use crate::morrpc::MorRpc;

impl MorRpc {
    pub fn session_prompt_request(
        &self,
        session_id: &str,
        prompt: &serde_json::Value,
        request_id: &str,
    ) -> Result<RpcMessage> {
        let prompt_str = serde_json::to_string(prompt)?;

        // CRITICAL: Session IDs MUST be lowercased before signing.
        //
        // The Morpheus provider (Go/Lumerin proxy-router) deserializes our
        // sessionid JSON field into Go's common.Hash, which internally stores
        // bytes. When Go re-serializes to verify the signature, common.Hash
        // ALWAYS produces lowercase hex (e.g. "0xfa42..."). If we sign with
        // mixed-case hex from the chain (e.g. "0xFA42..."), the provider
        // re-marshals as lowercase, the bytes differ, Keccak256 differs,
        // and the signature check fails with "invalid signature".
        //
        // This was the root cause of the ~900 token ceiling: shorter prompts
        // sometimes worked because the session ID happened to be all-lowercase.
        // Longer prompts failed reliably because more sessions were involved
        // and mixed-case IDs were more common.
        //
        // Fix confirmed with Go sigverify diagnostic (drm3-lumerin-pnode) and
        // tested up to 10KB payloads / 1,688 prompt tokens against live provider.
        //
        // DO NOT REMOVE THIS. DO NOT REFACTOR THIS INTO session_id.
        let sessionid_lower = session_id.to_lowercase();

        let unsigned_params = SessionPromptReqUnsigned {
            sessionid: sessionid_lower.clone(),
            message: prompt_str.clone(),
            timestamp: Self::timestamp_ms()?,
        };

        let signature = self.sign(&unsigned_params)?;

        let signed_params = SessionPromptReq {
            signature,
            sessionid: sessionid_lower,
            message: unsigned_params.message,
            timestamp: unsigned_params.timestamp,
        };

        let params_json = serde_json::to_string(&signed_params)?;

        if std::env::var("PISTACHIO_DUMP_SIGNING_BYTES").is_ok() {
            let ts = Self::timestamp_ms().unwrap_or(0);
            let params_path = format!("/tmp/pistachio_params_{}.json", ts);
            let _ = std::fs::write(&params_path, &params_json);
            tracing::warn!(
                "DUMP: signed params ({} bytes) -> {}",
                params_json.len(),
                params_path
            );
        }

        Ok(RpcMessage {
            id: request_id.to_string(),
            method: "session.prompt".to_string(),
            params_json,
        })
    }

    pub fn session_report_request(&self, session_id: &str, request_id: &str) -> Result<RpcMessage> {
        let unsigned_params = SessionReportReqUnsigned {
            timestamp: Self::timestamp_ms()?,
            message: session_id.to_string(),
        };

        let signature = self.sign(&unsigned_params)?;

        let signed_params = SessionReportReq {
            signature,
            timestamp: unsigned_params.timestamp,
            message: unsigned_params.message,
        };

        let params_json = serde_json::to_string(&signed_params)?;

        Ok(RpcMessage {
            id: request_id.to_string(),
            method: "session.report".to_string(),
            params_json,
        })
    }

    pub fn session_request(&self, bid_id: &str, spend: &str) -> Result<RpcMessage> {
        let user_address = self.address();
        let request_id = uuid::Uuid::new_v4().to_string();
        self.session_request_full(&user_address, spend, bid_id, &request_id)
    }

    pub fn session_request_full(
        &self,
        user_address: &str,
        spend: &str,
        bid_id: &str,
        request_id: &str,
    ) -> Result<RpcMessage> {
        let pubkey = self.public_key_hex();

        let unsigned_params = SessionReqUnsigned {
            user: user_address.to_lowercase(),
            key: pubkey.clone(),
            spend: spend.to_string(),
            timestamp: Self::timestamp_ms()?,
            bidid: bid_id.to_string(),
        };

        let unsigned_json = serde_json::to_string(&unsigned_params)?;
        tracing::debug!("Signing JSON ({} bytes)", unsigned_json.len());

        let signature = self.sign(&unsigned_params)?;

        let signed_params = SessionReq {
            signature,
            user: unsigned_params.user,
            key: unsigned_params.key,
            spend: unsigned_params.spend,
            timestamp: unsigned_params.timestamp,
            bidid: unsigned_params.bidid,
        };

        let params_json = serde_json::to_string(&signed_params)?;

        Ok(RpcMessage {
            id: request_id.to_string(),
            method: "session.request".to_string(),
            params_json,
        })
    }

    pub fn session_prompt_request_encrypted(
        &self,
        session_id: &str,
        prompt: &serde_json::Value,
        request_id: &str,
        provider_pubkey: &str,
    ) -> Result<RpcMessage> {
        let prompt_str = serde_json::to_string(prompt)?;

        let encrypted_message = self.encrypt(prompt_str.as_bytes(), provider_pubkey)?;
        tracing::debug!(
            "Encrypted prompt ({} chars -> {} chars)",
            prompt_str.len(),
            encrypted_message.len()
        );

        // CRITICAL: lowercase session ID before signing. See comment in
        // session_prompt_request() for the full explanation. Same bug, same fix.
        let sessionid_lower = session_id.to_lowercase();

        let unsigned_params = SessionPromptReqUnsigned {
            sessionid: sessionid_lower.clone(),
            message: encrypted_message.clone(),
            timestamp: Self::timestamp_ms()?,
        };

        let signature = self.sign(&unsigned_params)?;

        let signed_params = SessionPromptReq {
            signature,
            sessionid: sessionid_lower,
            message: unsigned_params.message,
            timestamp: unsigned_params.timestamp,
        };

        let params_json = serde_json::to_string(&signed_params)?;

        Ok(RpcMessage {
            id: request_id.to_string(),
            method: "session.prompt".to_string(),
            params_json,
        })
    }

    pub(crate) fn parse_response_message(&self, message_str: &str) -> Result<serde_json::Value> {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(message_str) {
            tracing::debug!("Parsed response as plain JSON");
            return Ok(parsed);
        }

        if message_str.starts_with("0x")
            || (message_str.len() > 100 && message_str.chars().all(|c| c.is_ascii_hexdigit()))
        {
            tracing::debug!("Response appears to be encrypted, attempting decrypt");
            match self.decrypt(message_str) {
                Ok(decrypted) => {
                    let decrypted_str = String::from_utf8(decrypted).map_err(|e| {
                        Error::sdk("decrypt", format!("Decrypted message not UTF-8: {}", e))
                    })?;
                    tracing::debug!("Decrypted response: {}", decrypted_str);
                    return serde_json::from_str(&decrypted_str).map_err(|e| {
                        Error::sdk(
                            "parse_response",
                            format!("Failed to parse decrypted response: {}", e),
                        )
                    });
                }
                Err(e) => {
                    tracing::warn!("ECIES decrypt failed: {}", e);
                }
            }
        }

        tracing::debug!("Returning raw message: {}", message_str);
        Ok(serde_json::json!({
            "message": message_str
        }))
    }
}
