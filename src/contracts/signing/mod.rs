use crate::error::{Error, Result};
use alloy::network::EthereumWallet;
use alloy::primitives::Address;
use alloy::providers::ProviderBuilder;
use alloy::signers::local::PrivateKeySigner;
use std::str::FromStr;

pub(crate) fn check_rpc_rate_limit(err: &str) {
    if err.contains("429")
        || err.contains("Monthly capacity limit exceeded")
        || err.contains("rate limit")
        || err.contains("over rate")
        || err.contains("Too Many Requests")
    {
        crate::alerts::set(
            "rpc_rate_limit",
            crate::alerts::AlertSeverity::Critical,
            "Blockchain RPC Rate Limited",
            "Base RPC rate limited (429). Staking, session closes, and chain writes are failing. Check Settings > RPC to add a reliable endpoint, or wait for the rate limit to reset.",
        );
    }
}

pub(crate) fn clear_rpc_rate_limit() {
    crate::alerts::clear("rpc_rate_limit");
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
    alloy::providers::RootProvider<alloy::transports::http::Http<reqwest::Client>>,
    alloy::transports::http::Http<reqwest::Client>,
    alloy::network::Ethereum,
>;

pub struct SigningContractClient {
    pub(crate) provider: SigningProvider,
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
        let key_bytes = private_key.strip_prefix("0x").unwrap_or(private_key);
        let signer: PrivateKeySigner = key_bytes
            .parse()
            .map_err(|e| Error::config(format!("Invalid private key: {}", e)))?;

        let wallet_address = signer.address();
        let signer_clone = signer.clone();
        let wallet = EthereumWallet::from(signer);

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
            .on_http(
                rpc_url
                    .parse()
                    .map_err(|e| Error::config(format!("Invalid RPC URL: {}", e)))?,
            );

        let diamond = Address::from_str(diamond_address)
            .map_err(|e| Error::config(format!("Invalid diamond address: {}", e)))?;

        let mor_token = Address::from_str(mor_token_address)
            .map_err(|e| Error::config(format!("Invalid MOR token address: {}", e)))?;

        Ok(Self {
            provider,
            diamond_address: diamond,
            mor_token_address: mor_token,
            wallet_address,
            signer: signer_clone,
        })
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
