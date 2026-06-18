use crate::error::{Error, Result};
use sha3::{Digest, Keccak256};

use super::protocol::TcpContext;
use super::types::*;
use super::MorRpc;

impl MorRpc {
    pub async fn initiate_session(
        &self,
        provider_url: &str,
        bid_id: &str,
        spend: &str,
    ) -> Result<(String, Vec<u8>, Vec<u8>)> {
        let message = self.session_request(bid_id, spend)?;
        tracing::info!(
            "Sending session.request to {} for bid {}",
            provider_url,
            bid_id
        );
        tracing::debug!(
            "session.request prepared ({} bytes)",
            message.params_json.len()
        );

        let ctx = TcpContext {
            bid_id: Some(bid_id.to_string()),
            ..Default::default()
        };
        let response = self.send_with_context(provider_url, &message, &ctx).await?;

        let result = response.result.ok_or_else(|| {
            Error::sdk(
                "no_result",
                "Provider returned no result for session initiation",
            )
        })?;

        tracing::info!("Provider response: {:?}", result);

        let init_res: SessionInitRes = serde_json::from_value(result.clone()).map_err(|e| {
            Error::sdk(
                "parse_response",
                format!(
                    "Failed to parse session init response: {} (raw: {:?})",
                    e, result
                ),
            )
        })?;

        tracing::info!("Got session approval from provider");
        tracing::info!(
            "Parsed fields: user={}, pubKey len={}, approval len={}, approvalSig len={}",
            init_res.user,
            init_res.pub_key.len(),
            init_res.approval.len(),
            init_res.approval_sig.len()
        );

        let provider_address = Self::pubkey_to_address(&init_res.pub_key)?;
        tracing::info!("Provider address (from pubKey): {}", provider_address);

        verify_approval_signature(&init_res, &provider_address)?;
        verify_approval_bid_id(&init_res, bid_id)?;

        let approval_bytes = hex::decode(init_res.approval.trim_start_matches("0x"))
            .map_err(|e| Error::sdk("parse_approval", format!("Invalid approval hex: {}", e)))?;

        let approval_sig_bytes = hex::decode(init_res.approval_sig.trim_start_matches("0x"))
            .map_err(|e| {
                Error::sdk(
                    "parse_approval_sig",
                    format!("Invalid approval sig hex: {}", e),
                )
            })?;

        if approval_sig_bytes.len() == 65 {
            let v = approval_sig_bytes[64];
            tracing::info!("Original signature v value: {}", v);
        }

        Ok((provider_address, approval_bytes, approval_sig_bytes))
    }
}

fn verify_approval_signature(init_res: &SessionInitRes, provider_address: &str) -> Result<()> {
    let approval_bytes = hex::decode(init_res.approval.trim_start_matches("0x"))
        .map_err(|e| Error::sdk("verify", format!("Invalid approval hex: {}", e)))?;
    let sig_bytes = hex::decode(init_res.approval_sig.trim_start_matches("0x"))
        .map_err(|e| Error::sdk("verify", format!("Invalid sig hex: {}", e)))?;

    if sig_bytes.len() != 65 {
        return Err(Error::sdk(
            "verify_failed",
            format!(
                "Invalid approval signature length: expected 65, got {}",
                sig_bytes.len()
            ),
        ));
    }

    let plain_hash: [u8; 32] = Keccak256::digest(&approval_bytes).into();

    let prefix = format!("\x19Ethereum Signed Message:\n{}", approval_bytes.len());
    let eth_hash: [u8; 32] = {
        let mut hasher = Keccak256::new();
        hasher.update(prefix.as_bytes());
        hasher.update(&approval_bytes);
        hasher.finalize().into()
    };

    let double_hash: [u8; 32] = {
        let prefix = "\x19Ethereum Signed Message:\n32".to_string();
        let mut hasher = Keccak256::new();
        hasher.update(prefix.as_bytes());
        hasher.update(plain_hash);
        hasher.finalize().into()
    };

    let hex_no_prefix = init_res.approval.trim_start_matches("0x");
    let hex_hash: [u8; 32] = Keccak256::digest(hex_no_prefix.as_bytes()).into();

    let hex_eth: [u8; 32] = {
        let prefix = format!("\x19Ethereum Signed Message:\n{}", hex_no_prefix.len());
        let mut hasher = Keccak256::new();
        hasher.update(prefix.as_bytes());
        hasher.update(hex_no_prefix.as_bytes());
        hasher.finalize().into()
    };

    let hashes = [
        ("plain", plain_hash),
        ("eth_data", eth_hash),
        ("eth_hash", double_hash),
        ("hex_str", hex_hash),
        ("eth_hex", hex_eth),
    ];

    for (name, hash) in hashes {
        if let Ok(recovered) = MorRpc::recover_signer(&hash, &sig_bytes) {
            if recovered.to_lowercase() == provider_address.to_lowercase() {
                tracing::info!("✓ {} hash matches provider address: {}", name, recovered);
                return Ok(());
            } else {
                tracing::debug!("{} recovers to {} (not match)", name, recovered);
            }
        }
    }

    Err(Error::sdk(
        "verify_failed",
        format!(
            "Provider approval signature verification failed: no hash format matched provider {}",
            provider_address
        ),
    ))
}

fn verify_approval_bid_id(init_res: &SessionInitRes, bid_id: &str) -> Result<()> {
    let approval_bytes = hex::decode(init_res.approval.trim_start_matches("0x"))
        .map_err(|e| Error::sdk("parse_approval", format!("Invalid approval hex: {}", e)))?;

    if approval_bytes.len() >= 128 {
        let approval_bid_id = format!("0x{}", hex::encode(&approval_bytes[0..32]));
        let expected_bid_id = bid_id.to_lowercase();
        let actual_bid_id = approval_bid_id.to_lowercase();

        if actual_bid_id != expected_bid_id {
            tracing::error!(
                "BID_ID MISMATCH! We sent: {}, provider approval contains: {}",
                expected_bid_id,
                actual_bid_id
            );
            return Err(Error::sdk(
                "bid_mismatch",
                format!(
                    "Provider approval contains different bid_id. Expected: {}, Got: {}. Provider may be using stale/different bid.",
                    expected_bid_id, actual_bid_id
                ),
            ));
        } else {
            tracing::info!("✓ Bid ID verified in approval: {}", &actual_bid_id[..18]);
        }

        let chain_id_bytes = &approval_bytes[32..64];
        let chain_id = u64::from_be_bytes(chain_id_bytes[24..32].try_into().unwrap_or([0u8; 8]));
        let user_in_approval = format!("0x{}", hex::encode(&approval_bytes[76..96]));
        tracing::debug!(
            "Approval details: chainId={}, user={}",
            chain_id,
            user_in_approval
        );
    } else {
        tracing::warn!(
            "Approval too short to verify: {} bytes (expected 128+)",
            approval_bytes.len()
        );
    }

    Ok(())
}
