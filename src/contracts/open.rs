use crate::error::{Error, Result};
use alloy::primitives::U256;

use super::abi::*;
use super::signing::{check_rpc_rate_limit, clear_rpc_rate_limit, SigningContractClient};

impl SigningContractClient {
    pub async fn open_session_with_approval(
        &self,
        stake: U256,
        approval: Vec<u8>,
        approval_sig: Vec<u8>,
    ) -> Result<String> {
        tracing::info!(
            "Opening session: user={:?}, stake {}, approval len={}, sig len={}",
            self.wallet_address,
            stake,
            approval.len(),
            approval_sig.len()
        );

        let router = ISessionRouter::new(self.diamond_address, &self.provider);

        let approval_bytes = alloy::primitives::Bytes::from(approval);
        let approval_sig_bytes = alloy::primitives::Bytes::from(approval_sig);

        tracing::info!(
            "Opening session: user={:?}, amount={}, isDirectPaymentFromUser=false",
            self.wallet_address,
            stake
        );
        tracing::debug!("Approval bytes: 0x{}", hex::encode(&approval_bytes));
        tracing::debug!("Approval sig: 0x{}", hex::encode(&approval_sig_bytes));

        let tx = router.openSession(
            self.wallet_address,
            stake,
            false,
            approval_bytes,
            approval_sig_bytes,
        );

        let pending = match tokio::time::timeout(TX_SEND_TIMEOUT, tx.send()).await {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => {
                let msg = format!("Failed to send tx: {}", e);
                check_rpc_rate_limit(&msg);
                return Err(Error::sdk("open_session", msg));
            }
            Err(_) => {
                let msg = "RPC not responding — openSession tx timed out after 30s. Check your Alchemy plan or RPC configuration.".to_string();
                check_rpc_rate_limit(&msg);
                return Err(Error::sdk("rpc_timeout", msg));
            }
        };

        let receipt = tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt())
            .await
            .map_err(|_| {
                Error::sdk(
                    "open_session",
                    "Timeout waiting for tx confirmation (RPC may be rate-limited)".to_string(),
                )
            })?
            .map_err(|e| {
                let msg = format!("Failed to get receipt: {}", e);
                check_rpc_rate_limit(&msg);
                Error::sdk("open_session", msg)
            })?;

        let tx_hash = format!("{:?}", receipt.transaction_hash);
        tracing::info!("Session tx submitted: {}", tx_hash);

        if !receipt.status() {
            return Err(Error::sdk(
                "open_session",
                format!("Transaction reverted. Check BaseScan: {}", tx_hash),
            ));
        }
        tracing::info!("Session tx confirmed successful");
        clear_rpc_rate_limit();

        use alloy::primitives::keccak256;
        let session_opened_sig = keccak256("SessionOpened(address,bytes32,address)");
        for log in receipt.inner.logs() {
            let topics = log.topics();
            if topics.len() >= 3 && topics[0] == session_opened_sig {
                let session_id = format!("0x{}", hex::encode(topics[2]));
                tracing::info!("On-chain session ID: {}", &session_id[..18]);
                return Ok(session_id);
            }
        }

        tracing::warn!("Could not extract session ID from receipt logs, using tx hash");
        Ok(tx_hash)
    }

    pub async fn open_session_direct(&self, stake: U256) -> Result<String> {
        tracing::info!(
            "Opening session with direct payment: user={:?}, stake={}",
            self.wallet_address,
            stake
        );

        let router = ISessionRouter::new(self.diamond_address, &self.provider);

        let empty_bytes = alloy::primitives::Bytes::new();
        tracing::info!(
            "Opening session: user={:?}, amount={}, isDirectPaymentFromUser=false",
            self.wallet_address,
            stake
        );
        let tx = router.openSession(
            self.wallet_address,
            stake,
            false,
            empty_bytes.clone(),
            empty_bytes,
        );

        let pending = tx
            .send()
            .await
            .map_err(|e| Error::sdk("open_session_direct", format!("Failed to send tx: {}", e)))?;

        let receipt = tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt())
            .await
            .map_err(|_| {
                Error::sdk(
                    "open_session_direct",
                    "Timeout waiting for tx confirmation (RPC may be rate-limited)".to_string(),
                )
            })?
            .map_err(|e| {
                Error::sdk(
                    "open_session_direct",
                    format!("Failed to get receipt: {}", e),
                )
            })?;

        let tx_hash = format!("{:?}", receipt.transaction_hash);
        tracing::info!("Session opened (direct), tx: {}", tx_hash);

        let user_addr_bytes = self.wallet_address.into_word();
        let contract_addr_bytes = self.diamond_address.into_word();

        for log in receipt.inner.logs() {
            let topics = log.topics();
            let data = log.data().data.as_ref();

            if data.len() >= 32 {
                let session_id = format!("0x{}", hex::encode(&data[0..32]));
                let is_zeros = data[0..32].iter().all(|&b| b == 0);
                let is_user = session_id == format!("0x{}", hex::encode(user_addr_bytes.0));
                let is_contract = session_id == format!("0x{}", hex::encode(contract_addr_bytes.0));

                if !is_zeros && !is_user && !is_contract {
                    tracing::info!("Session ID (from log data): {}", session_id);
                    return Ok(session_id);
                }
            }

            for (i, topic) in topics.iter().enumerate().skip(1) {
                if *topic != user_addr_bytes
                    && *topic != contract_addr_bytes
                    && !topic.0[0..12].iter().all(|&b| b == 0)
                {
                    let session_id = format!("0x{}", hex::encode(topic.0));
                    tracing::info!("Session ID (from topic[{}]): {}", i, session_id);
                    return Ok(session_id);
                }
            }
        }

        Err(Error::sdk(
            "open_session",
            format!(
                "Could not extract session ID from transaction logs. TX: {}. Check BaseScan for details.",
                tx_hash
            ),
        ))
    }
}
