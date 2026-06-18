//! Bid-level marketplace reads + cheapest-bid model lookup.

use crate::error::{Error, Result};
use alloy::primitives::{Address, U256};

use crate::contracts::abi::*;
use crate::contracts::diamond::ContractClient;

pub(super) type BidMatch = (Address, [u8; 32], String, String, [u8; 32], U256);

impl ContractClient {
    pub async fn get_bids_for_model(
        &self,
        model_id: [u8; 32],
        offset: u64,
        limit: u64,
    ) -> Result<Vec<[u8; 32]>> {
        let marketplace = IMarketplace::new(self.diamond_address, &self.provider);
        let result = marketplace
            .getModelBids(model_id.into(), U256::from(offset), U256::from(limit))
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get bids: {}", e)))?;

        Ok(result.bidIds.iter().map(|id| id.0).collect())
    }

    pub async fn get_bid_info(&self, bid_id: [u8; 32]) -> Result<Option<([u8; 32], U256)>> {
        use alloy::primitives::{keccak256, Bytes};
        use alloy::providers::Provider;

        let selector = &keccak256("getBid(bytes32)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&bid_id);

        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let result = self
            .provider
            .call(&tx)
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get bid: {}", e)))?;

        let data = result.as_ref();
        if data.len() < 128 {
            return Ok(None);
        }

        let mut model_id = [0u8; 32];
        model_id.copy_from_slice(&data[32..64]);

        let price = U256::from_be_slice(&data[64..96]);

        Ok(Some((model_id, price)))
    }

    pub async fn is_bid_active(&self, bid_id: [u8; 32]) -> Result<bool> {
        use alloy::primitives::{keccak256, Bytes};
        use alloy::providers::Provider;

        let selector = &keccak256("getBid(bytes32)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&bid_id);

        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let result = self
            .provider
            .call(&tx)
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get bid: {}", e)))?;

        let data = result.as_ref();
        if data.len() < 192 {
            tracing::warn!(
                "Bid 0x{}... not found (response too short: {} bytes)",
                hex::encode(&bid_id[..4]),
                data.len()
            );
            return Ok(false);
        }

        let deleted_at_bytes: [u8; 16] = data[176..192]
            .try_into()
            .map_err(|_| Error::sdk("parse_error", "Failed to parse deletedAt bytes"))?;
        let deleted_at = u128::from_be_bytes(deleted_at_bytes);

        if deleted_at != 0 {
            tracing::warn!(
                "Bid 0x{}... is DELETED (deletedAt={})",
                hex::encode(&bid_id[..4]),
                deleted_at
            );
            return Ok(false);
        }

        tracing::debug!(
            "Bid 0x{}... is active (deletedAt=0)",
            hex::encode(&bid_id[..4])
        );
        Ok(true)
    }

    pub async fn find_provider_with_bid_for_model(
        &self,
        model_name: &str,
    ) -> Result<Option<BidMatch>> {
        let providers = self.get_providers(0, 100).await?;

        let model_name_lower = model_name.to_lowercase();

        let mut matching_bids: Vec<BidMatch> = Vec::new();

        for provider_addr in providers {
            let bids = match self.get_provider_active_bids(provider_addr).await {
                Ok(bids) => bids,
                Err(_) => continue,
            };

            for bid_id in bids {
                if let Ok(Some((bid_model_id, price_per_second))) = self.get_bid_info(bid_id).await
                {
                    if let Ok(Some(bid_model_name)) = self.get_model_name(bid_model_id).await {
                        let bid_model_lower = bid_model_name.to_lowercase();
                        let base_name = model_name_lower.trim_end_matches(":web");
                        let bid_base = bid_model_lower.trim_end_matches(":web");

                        if bid_base == base_name || bid_model_lower == model_name_lower {
                            if let Ok(info) = self
                                .get_provider(&provider_addr.to_string().to_lowercase())
                                .await
                            {
                                if !info.endpoint.is_empty() {
                                    tracing::debug!(
                                        "Found bid from {:?} for '{}' at {} wei/sec",
                                        provider_addr,
                                        bid_model_name,
                                        price_per_second
                                    );
                                    matching_bids.push((
                                        provider_addr,
                                        bid_id,
                                        info.endpoint,
                                        bid_model_name,
                                        bid_model_id,
                                        price_per_second,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }

        if matching_bids.is_empty() {
            return Ok(None);
        }

        matching_bids.sort_by(|a, b| a.5.cmp(&b.5));

        let best = matching_bids.remove(0);
        let price_mor_per_day = (best.5.to::<u128>() as f64 * 86400.0) / 1e18;

        tracing::info!(
            "Selected CHEAPEST bid: provider {:?}, model '{}', price {:.6} MOR/day ({} wei/sec). Considered {} bids.",
            best.0,
            best.3,
            price_mor_per_day,
            best.5,
            matching_bids.len() + 1
        );

        Ok(Some(best))
    }
}
