//! Multicall3-batched marketplace discovery reads on Base mainnet.
//!
//! Collapses ~500–1,000+ sequential `getProvider`, `getProviderActiveBids`,
//! `getBid`, and `getModel` RPC calls during marketplace startup/refresh down
//! to ~8 pooled `eth_call`s — a >98% RPC demand reduction so Pistachio runs
//! smoothly on zero-cost public Base RPCs.

use std::collections::HashMap;
use std::str::FromStr;

use alloy::primitives::{keccak256, Address, Bytes, U256};
use alloy::sol_types::SolCall;

use crate::contracts::abi::{IMulticall3, MULTICALL3_ADDRESS};
use crate::contracts::diamond::{parse_bounded_usize, ContractClient, MAX_ARRAY_ITEMS};
use crate::contracts::ProviderInfo;

const MULTICALL_CHUNK_SIZE: usize = 100;

fn decode_provider_raw(addr: Address, data: &[u8]) -> Option<ProviderInfo> {
    if data.len() < 256 {
        return None;
    }
    let stake = U256::from_be_slice(&data[64..96]);
    let is_deleted = data[223] != 0;
    let str_offset_rel = parse_bounded_usize(&data[32..64], "endpoint offset", data.len()).ok()?;
    let str_len_pos = 32 + str_offset_rel;
    if str_len_pos + 32 > data.len() {
        return None;
    }
    let str_len =
        parse_bounded_usize(&data[str_len_pos..str_len_pos + 32], "endpoint len", 2048).ok()?;
    let str_start = str_len_pos + 32;
    let endpoint = if str_start + str_len <= data.len() && str_len > 0 {
        String::from_utf8_lossy(&data[str_start..str_start + str_len]).to_string()
    } else {
        String::new()
    };
    Some(ProviderInfo {
        address: addr,
        stake,
        endpoint,
        is_active: !is_deleted,
    })
}

fn decode_bids_array_raw(data: &[u8]) -> Vec<[u8; 32]> {
    if data.len() < 64 {
        return Vec::new();
    }
    let Ok(array_offset) = parse_bounded_usize(&data[0..32], "bids array offset", data.len())
    else {
        return Vec::new();
    };
    if array_offset + 32 > data.len() {
        return Vec::new();
    }
    let Ok(array_len) = parse_bounded_usize(
        &data[array_offset..array_offset + 32],
        "bids count",
        MAX_ARRAY_ITEMS,
    ) else {
        return Vec::new();
    };
    let mut bids = Vec::with_capacity(array_len.min(256));
    for i in 0..array_len {
        let start = array_offset + 32 + i * 32;
        let end = start + 32;
        if end <= data.len() {
            let mut bid = [0u8; 32];
            bid.copy_from_slice(&data[start..end]);
            bids.push(bid);
        }
    }
    bids
}

fn decode_bid_info_raw(data: &[u8]) -> Option<([u8; 32], U256)> {
    if data.len() < 128 {
        return None;
    }
    let mut model_id = [0u8; 32];
    model_id.copy_from_slice(&data[32..64]);
    let price = U256::from_be_slice(&data[64..96]);
    Some((model_id, price))
}

fn decode_model_name_raw(data: &[u8]) -> Option<String> {
    if data.len() < 256 {
        return None;
    }
    let name_offset = parse_bounded_usize(&data[160..192], "model name offset", data.len()).ok()?;
    let actual_offset = 32 + name_offset;
    if actual_offset + 32 > data.len() {
        return None;
    }
    let name_len = parse_bounded_usize(
        &data[actual_offset..actual_offset + 32],
        "model name len",
        200,
    )
    .ok()?;
    if name_len == 0 || actual_offset + 32 + name_len > data.len() {
        return None;
    }
    let name = String::from_utf8_lossy(&data[actual_offset + 32..actual_offset + 32 + name_len])
        .trim_matches('\0')
        .to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

impl ContractClient {
    async fn aggregate3_chunk(
        &self,
        calls: Vec<IMulticall3::Call3>,
        label: &str,
    ) -> Option<Vec<IMulticall3::Result>> {
        let mc_addr = Address::from_str(MULTICALL3_ADDRESS).ok()?;
        let encoded = IMulticall3::aggregate3Call { calls }.abi_encode();
        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(mc_addr)
            .input(Bytes::from(encoded).into());
        let raw = self.call_with_fallback(&tx, label).await.ok()?;
        let decoded = IMulticall3::aggregate3Call::abi_decode_returns(&raw, true).ok()?;
        Some(decoded.returnData)
    }

    /// Batch-fetch `ProviderInfo` for many provider addresses via Multicall3.
    pub async fn get_providers_batch(&self, addrs: &[Address]) -> HashMap<Address, ProviderInfo> {
        let mut out = HashMap::new();
        if addrs.is_empty() {
            return out;
        }
        let selector = &keccak256("getProvider(address)".as_bytes())[..4];
        for chunk in addrs.chunks(MULTICALL_CHUNK_SIZE) {
            let calls: Vec<IMulticall3::Call3> = chunk
                .iter()
                .map(|addr| {
                    let mut cd = Vec::with_capacity(36);
                    cd.extend_from_slice(selector);
                    cd.extend_from_slice(&[0u8; 12]);
                    cd.extend_from_slice(addr.as_slice());
                    IMulticall3::Call3 {
                        target: self.diamond_address,
                        allowFailure: true,
                        callData: Bytes::from(cd),
                    }
                })
                .collect();

            if let Some(results) = self.aggregate3_chunk(calls, "multicall3.getProvider").await {
                if results.len() == chunk.len() {
                    for (&addr, item) in chunk.iter().zip(results.into_iter()) {
                        if item.success {
                            if let Some(info) = decode_provider_raw(addr, item.returnData.as_ref())
                            {
                                out.insert(addr, info);
                            }
                        }
                    }
                    continue;
                }
            }
            // Fallback to individual pooled reads for this chunk.
            for &addr in chunk {
                if let Ok(info) = self.get_provider(&format!("{:?}", addr)).await {
                    out.insert(addr, info);
                }
            }
        }
        out
    }

    /// Batch-fetch first page (100 bids) of `getProviderActiveBids` for many
    /// providers via Multicall3; falls back to full pagination only for any
    /// provider whose first page is full (100 bids).
    pub async fn get_provider_active_bids_batch(
        &self,
        addrs: &[Address],
    ) -> HashMap<Address, Vec<[u8; 32]>> {
        let mut out = HashMap::new();
        if addrs.is_empty() {
            return out;
        }
        let selector = &keccak256("getProviderActiveBids(address,uint256,uint256)".as_bytes())[..4];
        let zero_offset: [u8; 32] = U256::from(0u64).to_be_bytes();
        let page_limit: [u8; 32] = U256::from(100u64).to_be_bytes();

        for chunk in addrs.chunks(MULTICALL_CHUNK_SIZE) {
            let calls: Vec<IMulticall3::Call3> = chunk
                .iter()
                .map(|addr| {
                    let mut cd = Vec::with_capacity(100);
                    cd.extend_from_slice(selector);
                    cd.extend_from_slice(&[0u8; 12]);
                    cd.extend_from_slice(addr.as_slice());
                    cd.extend_from_slice(&zero_offset);
                    cd.extend_from_slice(&page_limit);
                    IMulticall3::Call3 {
                        target: self.diamond_address,
                        allowFailure: true,
                        callData: Bytes::from(cd),
                    }
                })
                .collect();

            if let Some(results) = self
                .aggregate3_chunk(calls, "multicall3.getProviderActiveBids")
                .await
            {
                if results.len() == chunk.len() {
                    for (&addr, item) in chunk.iter().zip(results.into_iter()) {
                        if item.success {
                            let bids = decode_bids_array_raw(item.returnData.as_ref());
                            if bids.len() >= 100 {
                                // Provider has >=100 bids; fetch full paginated list.
                                let full =
                                    self.get_provider_active_bids(addr).await.unwrap_or(bids);
                                out.insert(addr, full);
                            } else {
                                out.insert(addr, bids);
                            }
                        }
                    }
                    continue;
                }
            }
            for &addr in chunk {
                if let Ok(bids) = self.get_provider_active_bids(addr).await {
                    out.insert(addr, bids);
                }
            }
        }
        out
    }

    /// Batch-fetch `(model_id, price_per_second)` for many bid IDs via Multicall3.
    pub async fn get_bids_info_batch(
        &self,
        bid_ids: &[[u8; 32]],
    ) -> HashMap<[u8; 32], ([u8; 32], U256)> {
        let mut out = HashMap::new();
        if bid_ids.is_empty() {
            return out;
        }
        let selector = &keccak256("getBid(bytes32)".as_bytes())[..4];
        for chunk in bid_ids.chunks(MULTICALL_CHUNK_SIZE) {
            let calls: Vec<IMulticall3::Call3> = chunk
                .iter()
                .map(|bid_id| {
                    let mut cd = Vec::with_capacity(36);
                    cd.extend_from_slice(selector);
                    cd.extend_from_slice(bid_id);
                    IMulticall3::Call3 {
                        target: self.diamond_address,
                        allowFailure: true,
                        callData: Bytes::from(cd),
                    }
                })
                .collect();

            if let Some(results) = self.aggregate3_chunk(calls, "multicall3.getBid").await {
                if results.len() == chunk.len() {
                    for (&bid_id, item) in chunk.iter().zip(results.into_iter()) {
                        if item.success {
                            if let Some(info) = decode_bid_info_raw(item.returnData.as_ref()) {
                                out.insert(bid_id, info);
                            }
                        }
                    }
                    continue;
                }
            }
            for &bid_id in chunk {
                if let Ok(Some(info)) = self.get_bid_info(bid_id).await {
                    out.insert(bid_id, info);
                }
            }
        }
        out
    }

    /// Batch-fetch model names for many unique model IDs via Multicall3.
    pub async fn get_model_names_batch(&self, model_ids: &[[u8; 32]]) -> HashMap<[u8; 32], String> {
        let mut out = HashMap::new();
        if model_ids.is_empty() {
            return out;
        }
        let selector = &keccak256("getModel(bytes32)".as_bytes())[..4];
        for chunk in model_ids.chunks(MULTICALL_CHUNK_SIZE) {
            let calls: Vec<IMulticall3::Call3> = chunk
                .iter()
                .map(|model_id| {
                    let mut cd = Vec::with_capacity(36);
                    cd.extend_from_slice(selector);
                    cd.extend_from_slice(model_id);
                    IMulticall3::Call3 {
                        target: self.diamond_address,
                        allowFailure: true,
                        callData: Bytes::from(cd),
                    }
                })
                .collect();

            if let Some(results) = self.aggregate3_chunk(calls, "multicall3.getModel").await {
                if results.len() == chunk.len() {
                    for (&model_id, item) in chunk.iter().zip(results.into_iter()) {
                        if item.success {
                            if let Some(name) = decode_model_name_raw(item.returnData.as_ref()) {
                                out.insert(model_id, name);
                            }
                        }
                    }
                    continue;
                }
            }
            for &model_id in chunk {
                if let Ok(Some(name)) = self.get_model_name(model_id).await {
                    out.insert(model_id, name);
                }
            }
        }
        out
    }
}
