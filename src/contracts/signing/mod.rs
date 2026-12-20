use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::rpc::{PoolAlloyTransport, RpcReadCache};
use alloy::network::EthereumWallet;
use alloy::primitives::Address;
use alloy::providers::ProviderBuilder;
use alloy::rpc::client::RpcClient;
use alloy::signers::local::PrivateKeySigner;
use std::str::FromStr;

pub(crate) fn is_rpc_transport_or_limit_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    lower.contains("429")
        || lower.contains("403")
        || lower.contains("rate limit")
        || lower.contains("over rate")
        || lower.contains("too many requests")
        || lower.contains("monthly capacity")
        || lower.contains("archive requests")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("502")
        || lower.contains("503")
        || lower.contains("504")
        || lower.contains("525")
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn check_rpc_rate_limit(err: &str) {
    if is_rpc_transport_or_limit_error(err) {
        let current = crate::rpc::next_write_rpc();
        crate::rpc::mark_write_rpc_failed(&current);
    }
}

use alloy::providers::fillers::CachedNonceManager;

mod ops;

pub type SigningProvider = alloy::providers::fillers::FillProvider<
    alloy::providers::fillers::JoinFill<
        alloy::providers::fillers::JoinFill<
            alloy::providers::Identity,
            alloy::providers::fillers::JoinFill<
                alloy::providers::fillers::GasFiller,
                alloy::providers::fillers::JoinFill<
                    alloy::providers::fillers::BlobGasFiller,
                    alloy::providers::fillers::JoinFill<
                        alloy::providers::fillers::NonceFiller<CachedNonceManager>,
                        alloy::providers::fillers::ChainIdFiller,
                    >,
                >,
            >,
        >,
        alloy::providers::fillers::WalletFiller<EthereumWallet>,
    >,
    alloy::providers::RootProvider<PoolAlloyTransport>,
    PoolAlloyTransport,
    alloy::network::Ethereum,
>;

pub struct SigningContractClient {
    pub(crate) provider: SigningProvider,
    pub(crate) rpc_url: String,
    pub(crate) rpc_pool: Arc<drm3_rpc_pool::RpcPool>,
    pub(crate) pin_pool: bool,
    pub(crate) diamond_address: Address,
    pub(crate) mor_token_address: Address,
    pub(crate) wallet_address: Address,
    pub(crate) signer: PrivateKeySigner,
}

impl SigningContractClient {
    pub async fn new(
        rpc_url: &str,
        private_key: &str,
        diamond_address: &str,
        mor_token_address: &str,
    ) -> Result<Self> {
        let _: reqwest::Url = rpc_url
            .parse()
            .map_err(|e| Error::config(format!("Invalid RPC URL: {}", e)))?;

        let key_bytes = private_key.strip_prefix("0x").unwrap_or(private_key);
        let signer: PrivateKeySigner = key_bytes
            .parse()
            .map_err(|e| Error::config(format!("Invalid private key: {}", e)))?;

        let wallet_address = signer.address();
        let signer_clone = signer.clone();
        let wallet = EthereumWallet::from(signer);

        let is_local = crate::rpc::is_local_rpc_url(rpc_url);
        let rpc_pool = crate::rpc::pool_for_url(rpc_url);
        let pin_pool = is_local || !Arc::ptr_eq(&rpc_pool, &crate::rpc::shared_pool());
        let transport = if is_local {
            PoolAlloyTransport::with_pool(Arc::clone(&rpc_pool), Arc::new(RpcReadCache::new()))
        } else if pin_pool {
            PoolAlloyTransport::with_pool(Arc::clone(&rpc_pool), crate::rpc::shared_read_cache())
        } else {
            PoolAlloyTransport::shared()
        };
        let rpc_client = RpcClient::new(transport, is_local);

        use alloy::providers::fillers::{
            BlobGasFiller, ChainIdFiller, GasFiller, JoinFill, NonceFiller,
        };
        let fillers = JoinFill::new(
            GasFiller,
            JoinFill::new(
                BlobGasFiller,
                JoinFill::new(
                    NonceFiller::new(CachedNonceManager::default()),
                    ChainIdFiller::default(),
                ),
            ),
        );
        let provider = ProviderBuilder::new()
            .filler(fillers)
            .wallet(wallet)
            .on_client(rpc_client);

        let diamond = Address::from_str(diamond_address)
            .map_err(|e| Error::config(format!("Invalid diamond address: {}", e)))?;

        let mor_token = Address::from_str(mor_token_address)
            .map_err(|e| Error::config(format!("Invalid MOR token address: {}", e)))?;

        Ok(Self {
            provider,
            rpc_url: rpc_url.to_string(),
            rpc_pool,
            pin_pool,
            diamond_address: diamond,
            mor_token_address: mor_token,
            wallet_address,
            signer: signer_clone,
        })
    }

    pub(crate) fn active_pool(&self) -> Arc<drm3_rpc_pool::RpcPool> {
        if self.pin_pool {
            Arc::clone(&self.rpc_pool)
        } else {
            crate::rpc::shared_pool()
        }
    }

    pub(crate) fn note_write_rpc_error(&self, err: &str) {
        if is_rpc_transport_or_limit_error(err) {
            crate::rpc::mark_write_rpc_failed(&self.rpc_url);
        }
    }

    pub(crate) fn note_write_rpc_success(&self) {
        crate::rpc::mark_write_rpc_success(&self.rpc_url);
    }

    /// Poll `eth_getTransactionReceipt` through `drm3-rpc-pool` so a single
    /// write RPC returning 403/429 never loses track of an already-submitted tx.
    pub(crate) async fn wait_for_receipt_via_pool(
        &self,
        tx_hash: &str,
        timeout: Duration,
    ) -> Result<(bool, Vec<serde_json::Value>)> {
        let deadline = Instant::now() + timeout;
        let pool = self.active_pool();
        loop {
            let params = serde_json::json!([tx_hash]);
            if let Ok(val) = pool.call("eth_getTransactionReceipt", params).await {
                if let Some(obj) = val.as_object() {
                    let status_ok = obj
                        .get("status")
                        .and_then(|s| s.as_str())
                        .map(|s| s == "0x1" || s == "0x01")
                        .unwrap_or(false);
                    let logs = obj
                        .get("logs")
                        .and_then(|l| l.as_array())
                        .cloned()
                        .unwrap_or_default();
                    return Ok((status_ok, logs));
                }
            }
            if Instant::now() >= deadline {
                return Err(Error::sdk(
                    "tx_receipt",
                    format!(
                        "Timeout waiting for tx confirmation via RPC pool. Tx hash: {}",
                        tx_hash
                    ),
                ));
            }
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
    }

    pub fn wallet_address(&self) -> Address {
        self.wallet_address
    }

    pub fn diamond_address(&self) -> Address {
        self.diamond_address
    }

    pub fn provider_ref(&self) -> &SigningProvider {
        &self.provider
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_and_limit_classifier_catches_429_403_archive_and_timeouts() {
        assert!(is_rpc_transport_or_limit_error(
            "HTTP error 429 Too Many Requests"
        ));
        assert!(is_rpc_transport_or_limit_error(
            "HTTP error 403 Archive requests require a personal token"
        ));
        assert!(is_rpc_transport_or_limit_error("RPC timed out after 30s"));
        assert!(!is_rpc_transport_or_limit_error(
            "execution reverted: 0x63e209ea"
        ));
    }

    #[test]
    fn single_rpc_rate_limit_rotates_endpoint_without_global_critical_alert() {
        crate::alerts::clear("rpc_rate_limit");
        let first = crate::rpc::next_write_rpc();
        check_rpc_rate_limit("HTTP error 429 Too Many Requests");
        let second = crate::rpc::next_write_rpc();
        assert_ne!(
            first, second,
            "write RPC must rotate away from demoted endpoint"
        );
        assert!(
            !crate::alerts::active().iter().any(|a| a.id == "rpc_rate_limit"),
            "single endpoint 429 must not raise global CRITICAL banner while fallback RPCs are healthy"
        );
        crate::rpc::mark_write_rpc_success(&first);
    }
}
