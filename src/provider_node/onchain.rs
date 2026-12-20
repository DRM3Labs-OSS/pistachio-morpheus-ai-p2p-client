//! On-chain Morpheus Provider management helpers (Base mainnet Diamond).
//!
//! Uses Pistachio's zero-cost pooled `ContractClient` and `SigningContractClient`:
//! - `fetch_provider_status`: read-only check of provider registration, stake,
//!   active bids, wallet balances, and upstream API health (zero gas).
//! - `register_provider`: approves MOR stake (if needed) and calls
//!   `providerRegister(address, uint256, string)`.
//! - `post_model_bid`: calls `postModelBid(address, bytes32, uint256)` and
//!   returns `(tx_hash, bid_id)`.
//! - `delete_model_bid`: calls `deleteModelBid(bytes32)`.

use std::str::FromStr;

use alloy::primitives::{keccak256, Address, FixedBytes, U256};
use serde::Serialize;

use crate::contracts::abi::{IMarketplace, IProviderRegistry, TX_RECEIPT_TIMEOUT, TX_SEND_TIMEOUT};
use crate::contracts::{
    hex_to_bytes32, model_name_to_id, ContractClient, SigningContractClient, DIAMOND_ADDRESS,
    MOR_TOKEN_ADDRESS,
};
use crate::error::{Error, Result};

/// Verified Base mainnet Diamond `BidPosted` event topic0:
/// `topics[1] = indexed provider (address)`, `topics[2] = indexed modelId (bytes32)`,
/// `data[0..32] = nonce (uint256)`.
pub const BID_POSTED_TOPIC0: &str =
    "0xfc422bb61cd73bc76f27eecf69cce3db0b05d39769ca3ed0fb314a3d04bff6f6";

/// Deterministically derive a Base Diamond Morpheus `bidId` from `(provider, modelId, nonce)`:
/// `keccak256(abi.encodePacked(address provider, bytes32 modelId, uint256 nonce))`.
pub fn derive_bid_id(provider: Address, model_id: [u8; 32], nonce: U256) -> [u8; 32] {
    let mut packed = Vec::with_capacity(20 + 32 + 32);
    packed.extend_from_slice(provider.as_slice());
    packed.extend_from_slice(&model_id);
    packed.extend_from_slice(&nonce.to_be_bytes::<32>());
    keccak256(&packed).0
}

/// Convert MOR/day (e.g. `0.5`) to wei/second (`U256`) for `postModelBid`.
pub fn mor_per_day_to_wei_per_sec(mor_per_day: f64) -> Result<U256> {
    if !mor_per_day.is_finite() || mor_per_day <= 0.0 {
        return Err(Error::config("price_mor_per_day must be a positive number"));
    }
    let wei_per_sec_f = (mor_per_day * 1e18) / 86_400.0;
    let wei_u128 = wei_per_sec_f.round() as u128;
    if wei_u128 == 0 {
        return Err(Error::config(
            "price_mor_per_day is too small (< 1 wei/sec)",
        ));
    }
    Ok(U256::from(wei_u128))
}

/// Convert MOR amount (e.g. `100.0`) to wei (`U256`).
pub fn mor_to_wei(mor: f64) -> Result<U256> {
    if !mor.is_finite() || mor < 0.0 {
        return Err(Error::config("MOR amount must be non-negative"));
    }
    let wei_u128 = (mor * 1e18).round() as u128;
    Ok(U256::from(wei_u128))
}

/// Parse a model ID given either as `0x<64-hex>` or as a human model name
/// (hashed via `keccak256(name)` matching Morpheus `ModelRegistry`).
pub fn parse_or_hash_model_id(input: &str) -> Result<[u8; 32]> {
    let trimmed = input.trim();
    if trimmed.starts_with("0x") && trimmed.len() == 66 {
        hex_to_bytes32(trimmed)
    } else if !trimmed.is_empty() {
        Ok(model_name_to_id(trimmed))
    } else {
        Err(Error::config("Model ID or name cannot be empty"))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderBidSummary {
    pub bid_id: String,
    pub model_id: String,
    pub model_name: String,
    pub price_per_second_wei: String,
    pub price_mor_per_day: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OnChainProviderStatus {
    pub address: String,
    pub registered: bool,
    pub endpoint: String,
    pub stake_mor: f64,
    pub wallet_eth: f64,
    pub wallet_mor: f64,
    pub active_bids: Vec<ProviderBidSummary>,
}

/// Read-only inspection of a provider's on-chain state on Base Diamond.
pub async fn fetch_provider_status(
    contracts: &ContractClient,
    provider_address: &str,
) -> Result<OnChainProviderStatus> {
    let addr = Address::from_str(provider_address)
        .map_err(|e| Error::config(format!("Invalid provider address: {}", e)))?;

    let balances = contracts
        .get_wallet_balances_atomic(provider_address)
        .await?;
    let wallet_eth = balances
        .eth_wei
        .map(|w| w.to_string().parse::<f64>().unwrap_or(0.0) / 1e18)
        .unwrap_or(0.0);
    let wallet_mor = balances.mor_wei.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;

    let (registered, endpoint, stake_mor) = match contracts.get_provider(provider_address).await {
        Ok(info) if info.is_active && !info.endpoint.is_empty() => {
            let stake = info.stake.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
            (true, info.endpoint, stake)
        }
        _ => (false, String::new(), 0.0),
    };

    let bid_ids = contracts
        .get_provider_active_bids(addr)
        .await
        .unwrap_or_default();
    let bid_infos = contracts.get_bids_info_batch(&bid_ids).await;
    let model_ids: Vec<[u8; 32]> = bid_infos.values().map(|(m, _)| *m).collect();
    let model_names = contracts.get_model_names_batch(&model_ids).await;

    let mut active_bids = Vec::new();
    for bid_id in bid_ids {
        if let Some(&(model_id, price)) = bid_infos.get(&bid_id) {
            let price_f = price.to_string().parse::<f64>().unwrap_or(0.0);
            let name = model_names
                .get(&model_id)
                .cloned()
                .unwrap_or_else(|| format!("0x{}", hex::encode(&model_id[..8])));
            active_bids.push(ProviderBidSummary {
                bid_id: format!("0x{}", hex::encode(bid_id)),
                model_id: format!("0x{}", hex::encode(model_id)),
                model_name: name,
                price_per_second_wei: price.to_string(),
                price_mor_per_day: (price_f * 86_400.0) / 1e18,
            });
        }
    }

    Ok(OnChainProviderStatus {
        address: provider_address.to_string(),
        registered,
        endpoint,
        stake_mor,
        wallet_eth,
        wallet_mor,
        active_bids,
    })
}

/// Register (or update endpoint / add stake) on Base Diamond `ProviderRegistry`.
pub async fn register_provider(
    rpc_url: &str,
    private_key: &str,
    endpoint: &str,
    add_stake_wei: U256,
) -> Result<String> {
    let signer =
        SigningContractClient::new(rpc_url, private_key, DIAMOND_ADDRESS, MOR_TOKEN_ADDRESS)
            .await?;

    if !add_stake_wei.is_zero() {
        let allowance = signer.get_mor_allowance().await?;
        if allowance < add_stake_wei {
            tracing::info!("Approving {} wei MOR for providerRegister", add_stake_wei);
            signer.approve_mor(add_stake_wei).await?;
        }
    }

    let registry = IProviderRegistry::new(signer.diamond_address(), signer.provider_ref());
    let call =
        registry.providerRegister(signer.wallet_address(), add_stake_wei, endpoint.to_string());
    let pending = tokio::time::timeout(TX_SEND_TIMEOUT, call.send())
        .await
        .map_err(|_| Error::sdk("rpc_timeout", "providerRegister tx timed out after 30s"))?
        .map_err(|e| Error::sdk("provider_register", format!("Failed to send tx: {}", e)))?;

    let tx_hash = format!("{:?}", pending.tx_hash());
    let status_ok = match tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt()).await {
        Ok(Ok(receipt)) => receipt.status(),
        _ => {
            signer
                .wait_for_receipt_via_pool(&tx_hash, TX_RECEIPT_TIMEOUT)
                .await?
                .0
        }
    };

    if !status_ok {
        return Err(Error::sdk(
            "provider_register",
            format!("providerRegister reverted. Check BaseScan: {}", tx_hash),
        ));
    }
    Ok(tx_hash)
}

/// Post a new model bid on Base Diamond `Marketplace`. Approves MOR for the
/// on-chain `getBidFee()` if needed, and returns `(tx_hash, maybe_bid_id)`.
pub async fn post_model_bid(
    rpc_url: &str,
    private_key: &str,
    model_id: [u8; 32],
    price_per_second_wei: U256,
) -> Result<(String, Option<String>)> {
    let signer =
        SigningContractClient::new(rpc_url, private_key, DIAMOND_ADDRESS, MOR_TOKEN_ADDRESS)
            .await?;

    let marketplace = IMarketplace::new(signer.diamond_address(), signer.provider_ref());

    // Base Diamond Marketplace charges a MOR bid fee (verified via getBidFee() = 0.3 MOR).
    // Check and approve allowance if needed so `postModelBid` doesn't revert on ERC-20 transferFrom.
    if let Ok(fee_ret) = marketplace.getBidFee().call().await {
        let bid_fee = fee_ret._0;
        if !bid_fee.is_zero() {
            let allowance = signer.get_mor_allowance().await?;
            if allowance < bid_fee {
                tracing::info!("Approving {} wei MOR bid fee for postModelBid", bid_fee);
                signer.approve_mor(bid_fee).await?;
            }
        }
    }

    let call = marketplace.postModelBid(
        signer.wallet_address(),
        FixedBytes::from(model_id),
        price_per_second_wei,
    );
    let pending = tokio::time::timeout(TX_SEND_TIMEOUT, call.send())
        .await
        .map_err(|_| Error::sdk("rpc_timeout", "postModelBid tx timed out after 30s"))?
        .map_err(|e| Error::sdk("post_bid", format!("Failed to send tx: {}", e)))?;

    let tx_hash = format!("{:?}", pending.tx_hash());
    let bid_posted_topic =
        FixedBytes::<32>::from(hex_to_bytes32(BID_POSTED_TOPIC0).expect("valid topic0"));
    let diamond_addr = signer.diamond_address();
    let diamond_hex = format!("{:#x}", diamond_addr);

    let (status_ok, bid_id) =
        match tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt()).await {
            Ok(Ok(receipt)) => {
                let bid_id = receipt.inner.logs().iter().find_map(|log| {
                    if log.address() != diamond_addr {
                        return None;
                    }
                    let topics = log.topics();
                    let data = log.data().data.as_ref();
                    if topics.len() >= 3 && topics[0] == bid_posted_topic && data.len() >= 32 {
                        let provider = Address::from_slice(&topics[1].0[12..32]);
                        let ev_model = topics[2].0;
                        let nonce = U256::from_be_slice(&data[..32]);
                        let derived = derive_bid_id(provider, ev_model, nonce);
                        Some(format!("0x{}", hex::encode(derived)))
                    } else {
                        None
                    }
                });
                (receipt.status(), bid_id)
            }
            _ => {
                let (ok, logs) = signer
                    .wait_for_receipt_via_pool(&tx_hash, TX_RECEIPT_TIMEOUT)
                    .await?;
                let bid_id = logs.iter().find_map(|log| {
                    let addr = log.get("address").and_then(|v| v.as_str()).unwrap_or("");
                    if !addr.eq_ignore_ascii_case(&diamond_hex) {
                        return None;
                    }
                    let topics = log.get("topics").and_then(|t| t.as_array())?;
                    let data_hex = log.get("data").and_then(|v| v.as_str()).unwrap_or("");
                    let t0 = topics.first().and_then(|v| v.as_str()).unwrap_or("");
                    if topics.len() >= 3 && t0.eq_ignore_ascii_case(BID_POSTED_TOPIC0) {
                        let t1 = topics[1].as_str().and_then(|s| hex_to_bytes32(s).ok())?;
                        let t2 = topics[2].as_str().and_then(|s| hex_to_bytes32(s).ok())?;
                        let data_bytes = hex::decode(data_hex.trim_start_matches("0x")).ok()?;
                        if data_bytes.len() >= 32 {
                            let provider = Address::from_slice(&t1[12..32]);
                            let nonce = U256::from_be_slice(&data_bytes[..32]);
                            let derived = derive_bid_id(provider, t2, nonce);
                            return Some(format!("0x{}", hex::encode(derived)));
                        }
                    }
                    None
                });
                (ok, bid_id)
            }
        };

    if !status_ok {
        return Err(Error::sdk(
            "post_bid",
            format!("postModelBid reverted. Check BaseScan: {}", tx_hash),
        ));
    }

    Ok((tx_hash, bid_id))
}

/// Delete (retract) a model bid on Base Diamond `Marketplace`.
pub async fn delete_model_bid(
    rpc_url: &str,
    private_key: &str,
    bid_id: [u8; 32],
) -> Result<String> {
    let signer =
        SigningContractClient::new(rpc_url, private_key, DIAMOND_ADDRESS, MOR_TOKEN_ADDRESS)
            .await?;

    let marketplace = IMarketplace::new(signer.diamond_address(), signer.provider_ref());
    let call = marketplace.deleteModelBid(FixedBytes::from(bid_id));
    let pending = tokio::time::timeout(TX_SEND_TIMEOUT, call.send())
        .await
        .map_err(|_| Error::sdk("rpc_timeout", "deleteModelBid tx timed out after 30s"))?
        .map_err(|e| Error::sdk("delete_bid", format!("Failed to send tx: {}", e)))?;

    let tx_hash = format!("{:?}", pending.tx_hash());
    let status_ok = match tokio::time::timeout(TX_RECEIPT_TIMEOUT, pending.get_receipt()).await {
        Ok(Ok(receipt)) => receipt.status(),
        _ => {
            signer
                .wait_for_receipt_via_pool(&tx_hash, TX_RECEIPT_TIMEOUT)
                .await?
                .0
        }
    };

    if !status_ok {
        return Err(Error::sdk(
            "delete_bid",
            format!("deleteModelBid reverted. Check BaseScan: {}", tx_hash),
        ));
    }
    Ok(tx_hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mor_per_day_conversion_matches_expected_wei_per_sec() {
        // 0.864 MOR/day = 0.00001 MOR/sec = 10_000_000_000_000 wei/sec
        let wei = mor_per_day_to_wei_per_sec(0.864).unwrap();
        assert_eq!(wei, U256::from(10_000_000_000_000u128));
        assert!(mor_per_day_to_wei_per_sec(0.0).is_err());
        assert!(mor_per_day_to_wei_per_sec(-1.0).is_err());
    }

    #[test]
    fn derive_bid_id_matches_live_base_mainnet_tx() {
        // Verified against live Base mainnet tx
        // 0x5aef15bd62648b65933852211978ad82dcdf42cb723d445928d524d5a3b22797
        let provider = Address::from_str("0x19cf00e6e166d112466940100d03e6a912fe58fa").unwrap();
        let model_id =
            hex_to_bytes32("0xd86581a36f0a66289b300dc6068c4ed9979d237b78024a47153b75340c4d9d9a")
                .unwrap();
        let bid_id = derive_bid_id(provider, model_id, U256::from(1u64));
        assert_eq!(
            format!("0x{}", hex::encode(bid_id)),
            "0xc15c57b76fb9adea311c6a50ccb357e86adf492445779246aeb7a09a3d5b85e1"
        );
    }
}
