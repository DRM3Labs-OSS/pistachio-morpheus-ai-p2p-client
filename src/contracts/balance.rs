use crate::error::{Error, Result};
use alloy::primitives::{Address, Bytes, U256};
use alloy::providers::ProviderBuilder;
use std::str::FromStr;

use super::abi::*;
use super::diamond::ContractClient;

impl ContractClient {
    pub async fn get_mor_balance(&self, address: &str) -> Result<U256> {
        let addr = Address::from_str(address)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;

        let mut last_error = String::new();
        for rpc in FALLBACK_RPCS {
            let provider = match rpc.parse() {
                Ok(url) => ProviderBuilder::new().on_http(url),
                Err(_) => continue,
            };

            let token = IERC20::new(self.mor_token_address, &provider);

            match token.balanceOf(addr).call().await {
                Ok(balance) => {
                    tracing::debug!("Got balance from {}", rpc);
                    return Ok(balance._0);
                }
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("429") || err_str.contains("rate") {
                        tracing::debug!("RPC {} rate limited, trying next", rpc);
                    } else {
                        tracing::debug!("RPC {} error: {}, trying next", rpc, err_str);
                    }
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

    pub async fn get_user_stakes_on_hold_for(&self, address: &str) -> Result<(U256, U256)> {
        use alloy::primitives::keccak256;
        use alloy::rpc::types::TransactionRequest;

        let addr = Address::from_str(address)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;
        let selector = &keccak256("getUserStakesOnHold(address,uint8)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 64);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(addr.into_word().as_slice());
        let mut session_type = [0u8; 32];
        session_type[31] = 255;
        calldata.extend_from_slice(&session_type);

        let tx = TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let result = self.call_with_fallback(&tx, "getUserStakesOnHold").await?;
        let data = result.as_ref();
        if data.len() < 64 {
            return Err(Error::sdk(
                "contract_call",
                "getUserStakesOnHold returned too little data".to_string(),
            ));
        }

        Ok((
            U256::from_be_slice(&data[0..32]),
            U256::from_be_slice(&data[32..64]),
        ))
    }
}
