use crate::error::{Error, Result};
use alloy::primitives::{Address, U256};

use super::signing::SigningContractClient;
use super::ProviderInfo;

impl SigningContractClient {
    pub async fn get_model_bids(&self, model_id: [u8; 32]) -> Result<Vec<[u8; 32]>> {
        use alloy::providers::Provider;

        let selector =
            &alloy::primitives::keccak256("getModelActiveBids(bytes32,uint256,uint256)")[0..4];

        let offset = U256::from(0);
        let limit = U256::from(100);

        let mut calldata = Vec::with_capacity(4 + 96);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&model_id);
        calldata.extend_from_slice(&offset.to_be_bytes::<32>());
        calldata.extend_from_slice(&limit.to_be_bytes::<32>());

        let call = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(alloy::primitives::Bytes::from(calldata).into());

        let result = self
            .provider
            .call(&call)
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get bids: {}", e)))?;

        let data = result.as_ref();

        if data.len() < 64 {
            tracing::debug!("Bids response too short: {} bytes", data.len());
            return Ok(vec![]);
        }

        let array_offset: usize = U256::from_be_slice(&data[0..32]).try_into().unwrap_or(64);

        let total_count = U256::from_be_slice(&data[32..64]);
        tracing::debug!("Model has {} total bids", total_count);

        if array_offset + 32 > data.len() {
            return Ok(vec![]);
        }

        let array_len: usize = U256::from_be_slice(&data[array_offset..array_offset + 32])
            .try_into()
            .unwrap_or(0);

        let mut bids = Vec::with_capacity(array_len);
        for i in 0..array_len {
            let start = array_offset + 32 + i * 32;
            let end = start + 32;
            if end <= data.len() {
                let mut bid = [0u8; 32];
                bid.copy_from_slice(&data[start..end]);
                bids.push(bid);
            }
        }

        tracing::debug!("Found {} active bids for model", bids.len());
        Ok(bids)
    }

    pub async fn get_provider_active_bids(&self, provider: Address) -> Result<Vec<[u8; 32]>> {
        use alloy::providers::Provider;

        const PAGE_SIZE: usize = 100;
        const MAX_PAGES: usize = 20;

        let selector =
            &alloy::primitives::keccak256("getProviderActiveBids(address,uint256,uint256)")[0..4];

        let mut bids = Vec::new();
        for page in 0..MAX_PAGES {
            let offset = U256::from(page * PAGE_SIZE);
            let limit = U256::from(PAGE_SIZE);

            let mut calldata = Vec::with_capacity(4 + 96);
            calldata.extend_from_slice(selector);
            calldata.extend_from_slice(&[0u8; 12]);
            calldata.extend_from_slice(provider.as_slice());
            calldata.extend_from_slice(&offset.to_be_bytes::<32>());
            calldata.extend_from_slice(&limit.to_be_bytes::<32>());

            let call = alloy::rpc::types::TransactionRequest::default()
                .to(self.diamond_address)
                .input(alloy::primitives::Bytes::from(calldata).into());

            let result = self.provider.call(&call).await.map_err(|e| {
                Error::sdk(
                    "contract_call",
                    format!("Failed to get provider bids: {}", e),
                )
            })?;

            let data = result.as_ref();

            if data.len() < 64 {
                break;
            }

            let array_offset: usize = U256::from_be_slice(&data[0..32]).try_into().unwrap_or(64);

            if array_offset + 32 > data.len() {
                break;
            }

            let array_len: usize = U256::from_be_slice(&data[array_offset..array_offset + 32])
                .try_into()
                .unwrap_or(0);

            for i in 0..array_len {
                let start = array_offset + 32 + i * 32;
                let end = start + 32;
                if end <= data.len() {
                    let mut bid = [0u8; 32];
                    bid.copy_from_slice(&data[start..end]);
                    bids.push(bid);
                }
            }

            if array_len < PAGE_SIZE {
                break;
            }
        }

        tracing::debug!(
            "Found {} active bids for provider {:?}",
            bids.len(),
            provider
        );
        Ok(bids)
    }

    pub async fn get_provider(&self, provider_address: Address) -> Result<ProviderInfo> {
        use alloy::primitives::{keccak256, Bytes};
        use alloy::providers::Provider;

        let selector = &keccak256("getProvider(address)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&[0u8; 12]);
        calldata.extend_from_slice(provider_address.as_slice());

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

        let stake = U256::from_be_slice(&data[64..96]);
        let is_deleted = data[223] != 0;

        let str_offset_rel = U256::from_be_slice(&data[32..64])
            .try_into()
            .unwrap_or(0usize);
        let str_len_pos = 32 + str_offset_rel;

        let endpoint = if str_len_pos + 32 <= data.len() {
            let str_len = U256::from_be_slice(&data[str_len_pos..str_len_pos + 32])
                .try_into()
                .unwrap_or(0usize);
            let str_start = str_len_pos + 32;
            if str_start + str_len <= data.len() && str_len > 0 {
                String::from_utf8_lossy(&data[str_start..str_start + str_len]).to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        Ok(ProviderInfo {
            address: provider_address,
            stake,
            endpoint,
            is_active: !is_deleted,
        })
    }
}
