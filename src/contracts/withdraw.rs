use crate::error::{Error, Result};
use alloy::primitives::U256;

use super::abi::*;
use super::signing::SigningContractClient;
use super::SessionInfo;

impl SigningContractClient {
    pub async fn get_user_stakes_on_hold(&self) -> Result<(U256, U256)> {
        let router = ISessionRouter::new(self.diamond_address, &self.provider);

        let result = router
            .getUserStakesOnHold(self.wallet_address, 255)
            .call()
            .await
            .map_err(|e| {
                Error::sdk(
                    "get_user_stakes_on_hold",
                    format!("Failed to query on-hold stakes: {}", e),
                )
            })?;

        let available = result.available_;
        let on_hold = result.hold_;

        let available_f = available.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
        let hold_f = on_hold.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;

        tracing::info!(
            "User stakes on hold: {:.4} MOR available, {:.4} MOR still locked",
            available_f,
            hold_f
        );

        Ok((available, on_hold))
    }

    pub async fn withdraw_user_stakes(&self) -> Result<String> {
        let router = ISessionRouter::new(self.diamond_address, &self.provider);

        let call = router.withdrawUserStakes(self.wallet_address, 255);

        let pending = match tokio::time::timeout(TX_SEND_TIMEOUT, call.send()).await {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => {
                let msg = format!("Failed to send withdraw tx: {}", e);
                self.note_write_rpc_error(&msg);
                return Err(Error::sdk("withdraw_user_stakes", msg));
            }
            Err(_) => {
                let msg = "RPC not responding. withdraw tx timed out after 30s — failing over to next free Base RPC.".to_string();
                self.note_write_rpc_error(&msg);
                return Err(Error::sdk("rpc_timeout", msg));
            }
        };

        let tx_hash = format!("{:?}", pending.tx_hash());
        tracing::info!("Withdraw user stakes tx submitted: {}", tx_hash);

        let status_ok = match tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt()).await
        {
            Ok(Ok(receipt)) => receipt.status(),
            Ok(Err(e)) => {
                tracing::warn!(
                    "Withdraw receipt check failed ({}), polling via drm3-rpc-pool",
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
            self.note_write_rpc_success();
            tracing::info!("User stakes withdrawn successfully!");
            Ok(tx_hash)
        } else {
            Err(Error::sdk(
                "withdraw_user_stakes",
                "Transaction reverted".to_string(),
            ))
        }
    }

    pub async fn get_user_sessions(&self) -> Result<Vec<[u8; 32]>> {
        let router = ISessionRouter::new(self.diamond_address, &self.provider);
        let result = router
            .getUserSessions(self.wallet_address, U256::from(0), U256::from(200))
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get sessions: {}", e)))?;

        Ok(result.sessionIds.iter().map(|id| id.0).collect())
    }

    pub async fn get_session(&self, session_id: [u8; 32]) -> Result<SessionInfo> {
        let router = ISessionRouter::new(self.diamond_address, &self.provider);
        let session = router
            .getSession(session_id.into())
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get session: {}", e)))?;

        let marketplace = IMarketplace::new(self.diamond_address, &self.provider);
        let bid = marketplace
            .getBid(session._0.bidId)
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get bid: {}", e)))?;

        Ok(SessionInfo {
            id: session_id,
            user: session._0.user,
            provider: bid._0.provider,
            model_id: bid._0.modelId.0,
            bid_id: session._0.bidId.0,
            stake: session._0.stake,
            price_per_second: bid._0.pricePerSecond,
            opened_at: U256::from(session._0.openedAt),
            ends_at: U256::from(session._0.endsAt),
            closed_at: U256::from(session._0.closedAt),
        })
    }
}
