//! Provider-registry marketplace reads (active providers, provider info,
//! a provider's active bids, provider count).

use crate::error::{Error, Result};
use alloy::primitives::{Address, Bytes, U256};

use crate::contracts::diamond::{parse_bounded_usize, ContractClient, MAX_ARRAY_ITEMS};

impl ContractClient {
    pub async fn get_providers(&self, offset: u64, limit: u64) -> Result<Vec<Address>> {
        use alloy::primitives::keccak256;
        use alloy::providers::Provider;

        let selector = &keccak256("getActiveProviders(uint256,uint256)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32 * 2);
        calldata.extend_from_slice(selector);

        let offset_bytes: [u8; 32] = U256::from(offset).to_be_bytes();
        calldata.extend_from_slice(&offset_bytes);

        let limit_bytes: [u8; 32] = U256::from(limit).to_be_bytes();
        calldata.extend_from_slice(&limit_bytes);

        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let mut retry_delay = 2000u64;
        let max_retries = 5;
        let mut last_error = String::new();

        for attempt in 0..max_retries {
            match self.provider.call(&tx).await {
                Ok(result) => {
                    let data = result.as_ref();
                    if data.len() < 64 {
                        return Ok(Vec::new());
                    }

                    let offset_val = match parse_bounded_usize(
                        &data[0..32],
                        "provider array offset",
                        data.len(),
                    ) {
                        Ok(v) => v,
                        Err(_) => return Ok(Vec::new()),
                    };

                    if data.len() < offset_val + 32 {
                        return Ok(Vec::new());
                    }
                    let count = match parse_bounded_usize(
                        &data[offset_val..offset_val + 32],
                        "provider count",
                        MAX_ARRAY_ITEMS,
                    ) {
                        Ok(v) => v,
                        Err(_) => return Ok(Vec::new()),
                    };

                    let mut providers = Vec::with_capacity(count.min(256));
                    let addrs_start = offset_val + 32;
                    for i in 0..count {
                        let start = addrs_start + i * 32;
                        let end = start + 32;
                        if data.len() < end {
                            break;
                        }
                        let addr = Address::from_slice(&data[start + 12..end]);
                        providers.push(addr);
                    }

                    return Ok(providers);
                }
                Err(e) => {
                    last_error = e.to_string();
                    if (last_error.contains("429") || last_error.contains("rate"))
                        && attempt < max_retries - 1
                    {
                        tracing::debug!(
                            "Rate limited on providers, retrying in {}ms...",
                            retry_delay
                        );
                        tokio::time::sleep(tokio::time::Duration::from_millis(retry_delay)).await;
                        retry_delay *= 2;
                        continue;
                    }
                    return Err(Error::sdk(
                        "contract_call",
                        format!("Failed to get providers: {}", e),
                    ));
                }
            }
        }

        Err(Error::sdk(
            "contract_call",
            format!(
                "Failed to get providers after {} retries: {}",
                max_retries, last_error
            ),
        ))
    }

    pub async fn get_provider_active_bids(&self, provider: Address) -> Result<Vec<[u8; 32]>> {
        use alloy::primitives::{keccak256, Bytes};
        use alloy::providers::Provider;

        const PAGE_SIZE: usize = 100;
        const MAX_PAGES: usize = 20;

        let selector = &keccak256("getProviderActiveBids(address,uint256,uint256)")[0..4];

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
                .input(Bytes::from(calldata).into());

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

            let array_offset =
                match parse_bounded_usize(&data[0..32], "bids array offset", data.len()) {
                    Ok(v) => v,
                    Err(_) => break,
                };

            if array_offset + 32 > data.len() {
                break;
            }

            let array_len = match parse_bounded_usize(
                &data[array_offset..array_offset + 32],
                "bids count",
                MAX_ARRAY_ITEMS,
            ) {
                Ok(v) => v,
                Err(_) => break,
            };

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

    pub async fn get_provider_count(&self) -> Result<u64> {
        let providers = self.get_providers(0, 1000).await?;
        Ok(providers.len() as u64)
    }
}
