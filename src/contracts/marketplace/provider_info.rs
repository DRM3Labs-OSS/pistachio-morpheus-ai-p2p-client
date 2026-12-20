//! Decode a single provider's registry entry into `ProviderInfo`.

use crate::error::{Error, Result};
use alloy::primitives::{Address, U256};
use std::str::FromStr;

use crate::contracts::diamond::{parse_bounded_usize, ContractClient};
use crate::contracts::ProviderInfo;

impl ContractClient {
    pub async fn get_provider(&self, address: &str) -> Result<ProviderInfo> {
        use alloy::primitives::{keccak256, Bytes};
        use alloy::providers::Provider;

        let addr = Address::from_str(address)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;

        let selector = &keccak256("getProvider(address)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&[0u8; 12]);
        calldata.extend_from_slice(addr.as_slice());

        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let result =
            self.provider.call(&tx).await.map_err(|e| {
                Error::sdk("contract_call", format!("Failed to get provider: {}", e))
            })?;

        let data = result.as_ref();

        if data.len() < 256 {
            return Err(Error::sdk(
                "parse_error",
                format!("Provider data too short: {} bytes", data.len()),
            ));
        }

        let provider_addr = addr;
        let stake = U256::from_be_slice(&data[64..96]);
        let is_deleted = data[223] != 0;

        let str_offset_rel =
            match parse_bounded_usize(&data[32..64], "endpoint string offset", data.len()) {
                Ok(v) => v,
                Err(_) => {
                    tracing::warn!("Provider {}: endpoint offset out of range", addr);
                    0
                }
            };
        let str_len_pos = 32 + str_offset_rel;

        let endpoint = if str_len_pos + 32 <= data.len() {
            let str_len = parse_bounded_usize(
                &data[str_len_pos..str_len_pos + 32],
                "endpoint string length",
                2048,
            )
            .unwrap_or_default();
            let str_start = str_len_pos + 32;
            if str_start + str_len <= data.len() && str_len > 0 {
                String::from_utf8_lossy(&data[str_start..str_start + str_len]).to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        tracing::debug!(
            "Parsed provider {}: endpoint='{}', stake={}, isDeleted={}",
            addr,
            endpoint,
            stake,
            is_deleted
        );

        Ok(ProviderInfo {
            address: provider_addr,
            stake,
            endpoint,
            is_active: !is_deleted,
        })
    }
}
