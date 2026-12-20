use crate::error::{Error, Result};
use alloy::primitives::Bytes;

use super::abi::*;
use super::signing::SigningContractClient;

impl SigningContractClient {
    pub async fn close_session(&self, session_id: [u8; 32]) -> Result<String> {
        let router = ISessionRouter::new(self.diamond_address, &self.provider);

        let session = router
            .getSession(session_id.into())
            .call()
            .await
            .map_err(|e| Error::sdk("get_session", format!("Failed to get session: {}", e)))?;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let ends_at: u64 = session._0.endsAt.try_into().unwrap_or(u64::MAX);

        if ends_at < now {
            tracing::info!(
                "Closing expired session {} (expired {}s ago)",
                hex::encode(&session_id[..4]),
                now - ends_at
            );
        } else {
            tracing::info!(
                "Closing active session {} (ends in {}s)",
                hex::encode(&session_id[..4]),
                ends_at - now
            );
        }

        let receipt_bytes = Self::build_close_receipt(&session_id, now, 0, 0);

        use alloy::primitives::keccak256;
        use alloy::signers::Signer;

        let receipt_hash = keccak256(&receipt_bytes);
        let signature_result =
            self.signer.sign_hash(&receipt_hash).await.map_err(|e| {
                Error::sdk("close_session", format!("Failed to sign receipt: {}", e))
            })?;

        let sig_bytes = signature_result.as_bytes();
        let signature = Bytes::from(sig_bytes.to_vec());

        let call = router.closeSession(Bytes::from(receipt_bytes), signature);

        let pending = match tokio::time::timeout(TX_SEND_TIMEOUT, call.send()).await {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => {
                let err_str = format!("{}", e);
                if err_str.contains("2e980d14") {
                    tracing::error!("Close rejected: InsufficientRightsForOperation (delegation issue, not receipt)");
                }
                let msg = format!("Failed to send close tx: {}", e);
                self.note_write_rpc_error(&msg);
                return Err(Error::sdk("close_session", msg));
            }
            Err(_) => {
                let msg = "RPC not responding. closeSession tx timed out after 30s — failing over to next free Base RPC.".to_string();
                self.note_write_rpc_error(&msg);
                return Err(Error::sdk("rpc_timeout", msg));
            }
        };

        let tx_hash = format!("{:?}", pending.tx_hash());
        tracing::info!("Close session tx submitted: {}", tx_hash);

        let status_ok = match tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt()).await
        {
            Ok(Ok(receipt)) => receipt.status(),
            Ok(Err(e)) => {
                tracing::warn!(
                    "Close receipt check failed ({}), polling via drm3-rpc-pool",
                    e
                );
                self.note_write_rpc_error(&e.to_string());
                self.wait_for_receipt_via_pool(&tx_hash, TX_RECEIPT_TIMEOUT)
                    .await?
                    .0
            }
            Err(_) => {
                self.note_write_rpc_error("timeout");
                self.wait_for_receipt_via_pool(&tx_hash, std::time::Duration::from_secs(30))
                    .await?
                    .0
            }
        };

        if status_ok {
            tracing::info!("Session closed successfully!");
            self.note_write_rpc_success();
            Ok(tx_hash)
        } else {
            Err(Error::sdk(
                "close_session",
                "Transaction reverted".to_string(),
            ))
        }
    }

    pub async fn close_expired_session(
        &self,
        session_id: [u8; 32],
        provider_report: Option<(Vec<u8>, Vec<u8>)>,
    ) -> Result<String> {
        let router = ISessionRouter::new(self.diamond_address, &self.provider);

        let (receipt, signature) = if let Some((report_receipt, report_sig)) = provider_report {
            tracing::info!(
                "Closing session {} with PROVIDER-signed report (non-dispute)",
                hex::encode(&session_id[..4]),
            );
            (Bytes::from(report_receipt), Bytes::from(report_sig))
        } else {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();

            tracing::info!(
                "Closing session {} with legacy user-signed receipt fallback",
                hex::encode(&session_id[..4]),
            );

            let receipt_bytes = Self::build_close_receipt(&session_id, now, 0, 0);

            use alloy::primitives::keccak256;
            use alloy::signers::Signer;

            let receipt_hash = keccak256(&receipt_bytes);
            let signature_result = self.signer.sign_hash(&receipt_hash).await.map_err(|e| {
                Error::sdk("close_session", format!("Failed to sign receipt: {}", e))
            })?;

            let sig_bytes = signature_result.as_bytes();
            (Bytes::from(receipt_bytes), Bytes::from(sig_bytes.to_vec()))
        };

        let call = router.closeSession(receipt, signature);

        let pending = match tokio::time::timeout(TX_SEND_TIMEOUT, call.send()).await {
            Ok(Ok(p)) => p,
            Err(_) => {
                let msg = "RPC not responding. closeSession tx timed out after 30s — failing over to next free Base RPC.".to_string();
                self.note_write_rpc_error(&msg);
                return Err(Error::sdk("rpc_timeout", msg));
            }
            Ok(Err(e)) => {
                let err_str = format!("{}", e);
                if err_str.contains("e9fb372e") || err_str.contains("e9b372e") {
                    tracing::info!("Session already closed on-chain (SessionAlreadyClosed)");
                    return Ok("already_closed".to_string());
                }
                if err_str.contains("2e980d14") {
                    tracing::error!(
                        "Session close rejected: InsufficientRightsForOperation. \
                         The wallet may not be the session owner or delegatee."
                    );
                }
                let err_lower = err_str.to_lowercase();
                if err_lower.contains("transfer")
                    && (err_lower.contains("insufficient")
                        || err_lower.contains("exceeds balance")
                        || err_lower.contains("exceeds allowance"))
                {
                    tracing::error!("FUNDING POOL FAILURE: Session close reverted — the Morpheus protocol funding wallet may be drained. All session closes will fail network-wide until the multisig tops it up.");
                    return Err(Error::sdk(
                        "funding_pool_drained",
                        "Session close failed. The Morpheus protocol funding pool may be drained. This is a network-wide issue. Your MOR is safe but locked until the pool is replenished.",
                    ));
                }
                let msg = format!("Failed to send close tx: {}", e);
                self.note_write_rpc_error(&msg);
                return Err(Error::sdk("close_session", msg));
            }
        };

        let tx_hash = format!("{:?}", pending.tx_hash());
        tracing::info!("Close session tx submitted: {}", tx_hash);

        let status_ok = match tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt()).await
        {
            Ok(Ok(receipt)) => receipt.status(),
            Ok(Err(e)) => {
                tracing::warn!(
                    "Close receipt check failed ({}), polling via drm3-rpc-pool",
                    e
                );
                self.note_write_rpc_error(&e.to_string());
                self.wait_for_receipt_via_pool(&tx_hash, TX_RECEIPT_TIMEOUT)
                    .await?
                    .0
            }
            Err(_) => {
                self.note_write_rpc_error("timeout");
                self.wait_for_receipt_via_pool(&tx_hash, std::time::Duration::from_secs(30))
                    .await?
                    .0
            }
        };

        if status_ok {
            tracing::info!("Session closed successfully!");
            self.note_write_rpc_success();
            Ok(tx_hash)
        } else {
            Err(Error::sdk(
                "close_session",
                "Transaction reverted".to_string(),
            ))
        }
    }
}
