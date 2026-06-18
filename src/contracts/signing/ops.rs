//! Token + transaction operations on the signing client (balance, allowance,
//! approve, raw tx, ETH balance, close-receipt encoding).

use crate::error::{Error, Result};
use alloy::primitives::{Address, U256};
use alloy::providers::ProviderBuilder;
use std::str::FromStr;

use crate::contracts::abi::*;

use super::{check_rpc_rate_limit, SigningContractClient};

impl SigningContractClient {
    pub async fn eth_balance(&self) -> Result<U256> {
        use alloy::providers::Provider;
        self.provider
            .get_balance(self.wallet_address)
            .await
            .map_err(|e| Error::sdk("eth_balance", format!("Failed to check ETH balance: {}", e)))
    }

    pub async fn send_raw_tx(&self, to_address: &str, selector: &[u8]) -> Result<String> {
        use alloy::providers::Provider;
        use std::time::Duration;
        let to = Address::from_str(to_address)
            .map_err(|e| Error::sdk("send_raw_tx", format!("Invalid address: {}", e)))?;

        let call = alloy::rpc::types::TransactionRequest::default()
            .to(to)
            .input(alloy::primitives::Bytes::from(selector.to_vec()).into());

        let pending = self
            .provider
            .send_transaction(call)
            .await
            .map_err(|e| Error::sdk("send_raw_tx", format!("Failed to send tx: {}", e)))?;

        let receipt = tokio::time::timeout(Duration::from_secs(120), pending.get_receipt())
            .await
            .map_err(|_| Error::sdk("send_raw_tx", "Timeout waiting for tx confirmation"))?
            .map_err(|e| Error::sdk("send_raw_tx", format!("Failed to get receipt: {}", e)))?;

        let tx_hash = format!("{:?}", receipt.transaction_hash);

        if !receipt.status() {
            return Err(Error::sdk(
                "send_raw_tx",
                format!("Transaction reverted. Check BaseScan: {}", tx_hash),
            ));
        }

        Ok(tx_hash)
    }

    pub async fn get_mor_balance(&self) -> Result<U256> {
        let mut last_error = String::new();
        for rpc in FALLBACK_RPCS {
            let provider = match rpc.parse() {
                Ok(url) => ProviderBuilder::new().on_http(url),
                Err(_) => continue,
            };

            let token = IERC20::new(self.mor_token_address, &provider);

            match token.balanceOf(self.wallet_address).call().await {
                Ok(balance) => {
                    tracing::debug!("Got balance from {}", rpc);
                    return Ok(balance._0);
                }
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("429") || err_str.contains("rate") {
                        tracing::debug!("RPC {} rate limited, trying next", rpc);
                        last_error = err_str;
                        continue;
                    }
                    tracing::debug!("RPC {} error: {}, trying next", rpc, err_str);
                    last_error = err_str;
                    continue;
                }
            }
        }

        Err(Error::sdk(
            "contract_call",
            format!(
                "Failed to get balance - all {} RPCs failed: {}",
                FALLBACK_RPCS.len(),
                last_error
            ),
        ))
    }

    pub async fn approve_mor(&self, amount: U256) -> Result<String> {
        tracing::info!(
            "Approving {} MOR for spending by {}",
            amount,
            self.diamond_address
        );

        let token = IERC20::new(self.mor_token_address, &self.provider);

        let tx = token.approve(self.diamond_address, amount);
        let pending = match tokio::time::timeout(TX_SEND_TIMEOUT, tx.send()).await {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => {
                let msg = format!("Failed to send approve tx: {}", e);
                check_rpc_rate_limit(&msg);
                return Err(Error::sdk("approve", msg));
            }
            Err(_) => {
                let msg = "RPC not responding — approve tx timed out after 30s. Check your Alchemy plan or RPC configuration.".to_string();
                check_rpc_rate_limit(&msg);
                return Err(Error::sdk("rpc_timeout", msg));
            }
        };

        let receipt = tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt())
            .await
            .map_err(|_| {
                Error::sdk(
                    "approve",
                    "Timeout waiting for tx confirmation (RPC may be rate-limited)".to_string(),
                )
            })?
            .map_err(|e| Error::sdk("approve", format!("Failed to get receipt: {}", e)))?;

        let tx_hash = format!("{:?}", receipt.transaction_hash);
        tracing::info!("MOR approval tx: {}", tx_hash);

        Ok(tx_hash)
    }

    pub async fn get_mor_allowance(&self) -> Result<U256> {
        let mut last_error = String::new();
        for rpc in FALLBACK_RPCS {
            let provider = match rpc.parse() {
                Ok(url) => ProviderBuilder::new().on_http(url),
                Err(_) => continue,
            };

            let token = IERC20::new(self.mor_token_address, &provider);

            match token
                .allowance(self.wallet_address, self.diamond_address)
                .call()
                .await
            {
                Ok(allowance) => {
                    tracing::debug!("Got allowance from {}", rpc);
                    return Ok(allowance._0);
                }
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("429") || err_str.contains("rate") {
                        tracing::debug!("RPC {} rate limited, trying next", rpc);
                        last_error = err_str;
                        continue;
                    }
                    tracing::debug!("RPC {} error: {}, trying next", rpc, err_str);
                    last_error = err_str;
                    continue;
                }
            }
        }

        Err(Error::sdk(
            "contract_call",
            format!(
                "Failed to get allowance - all {} RPCs failed: {}",
                FALLBACK_RPCS.len(),
                last_error
            ),
        ))
    }

    pub(crate) fn build_close_receipt(
        session_id: &[u8; 32],
        now: u64,
        tps_scaled_1000: u32,
        ttft_ms: u32,
    ) -> Vec<u8> {
        let mut receipt = Vec::new();
        receipt.extend_from_slice(session_id);
        receipt.extend_from_slice(&U256::from(8453u64).to_be_bytes::<32>());
        let mut timestamp_bytes = [0u8; 32];
        timestamp_bytes[16..].copy_from_slice(&(now as u128).to_be_bytes());
        receipt.extend_from_slice(&timestamp_bytes);
        let mut tps_padded = [0u8; 32];
        tps_padded[28..].copy_from_slice(&tps_scaled_1000.to_be_bytes());
        receipt.extend_from_slice(&tps_padded);
        let mut ttft_padded = [0u8; 32];
        ttft_padded[28..].copy_from_slice(&ttft_ms.to_be_bytes());
        receipt.extend_from_slice(&ttft_padded);
        receipt
    }
}
