//! Session reads on the Diamond: enumerate, decode (typed + raw), count.

use crate::error::{Error, Result};
use alloy::primitives::{Address, Bytes, U256};
use std::str::FromStr;

use crate::contracts::abi::*;
use crate::contracts::SessionInfo;

use super::{parse_bounded_usize, ContractClient, MAX_ARRAY_ITEMS};

/// Recommended number of `getSession(bytes32)` reads per Multicall3 `eth_call`.
pub const MULTICALL_SESSION_BATCH_SIZE: usize = 100;

/// Decode a raw `getSession(bytes32)` return buffer into `(user, bid_id, stake, opened_at, ends_at, closed_at)`.
fn decode_raw_session_tuple(data: &[u8]) -> Result<(Address, [u8; 32], U256, U256, U256, U256)> {
    if data.len() < 288 {
        return Err(Error::sdk(
            "parse_error",
            format!(
                "Session data too short: {} bytes (need at least 288)",
                data.len()
            ),
        ));
    }
    let user = Address::from_slice(&data[44..64]);
    let mut bid_id = [0u8; 32];
    bid_id.copy_from_slice(&data[64..96]);
    let stake = U256::from_be_slice(&data[96..128]);
    let opened_at = U256::from_be_slice(&data[224..256]);
    let ends_at = U256::from_be_slice(&data[256..288]);
    let closed_at = if data.len() >= 320 {
        U256::from_be_slice(&data[288..320])
    } else {
        U256::ZERO
    };
    Ok((user, bid_id, stake, opened_at, ends_at, closed_at))
}

// getBid returns a fixed tuple. Unlike getSession it has no offset word.
fn decode_session_bid(data: &[u8]) -> Result<IMarketplace::Bid> {
    use alloy::sol_types::SolCall;
    IMarketplace::getBidCall::abi_decode_returns(data, true)
        .map(|result| result._0)
        .map_err(|e| Error::sdk("getBid", format!("Invalid bid: {e}")))
}

impl ContractClient {
    pub async fn get_user_sessions(
        &self,
        user: &str,
        offset: u64,
        limit: u64,
    ) -> Result<Vec<[u8; 32]>> {
        use alloy::primitives::keccak256;

        let addr = Address::from_str(user)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;

        let selector = &keccak256("getUserSessions(address,uint256,uint256)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32 * 3);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&[0u8; 12]);
        calldata.extend_from_slice(addr.as_slice());

        let offset_bytes: [u8; 32] = U256::from(offset).to_be_bytes();
        calldata.extend_from_slice(&offset_bytes);

        let limit_bytes: [u8; 32] = U256::from(limit).to_be_bytes();
        calldata.extend_from_slice(&limit_bytes);

        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let result = self.call_with_fallback(&tx, "getUserSessions").await?;
        let data = result.as_ref();
        if data.len() < 64 {
            return Ok(Vec::new());
        }

        let offset_val = match parse_bounded_usize(&data[0..32], "session array offset", data.len())
        {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };
        if data.len() < offset_val + 32 {
            return Ok(Vec::new());
        }
        let count = match parse_bounded_usize(
            &data[offset_val..offset_val + 32],
            "session count",
            MAX_ARRAY_ITEMS,
        ) {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };

        let mut session_ids = Vec::with_capacity(count.min(256));
        let ids_start = offset_val + 32;
        for i in 0..count {
            let start = ids_start + i * 32;
            let end = start + 32;
            if data.len() < end {
                break;
            }
            let mut id = [0u8; 32];
            id.copy_from_slice(&data[start..end]);
            session_ids.push(id);
        }

        Ok(session_ids)
    }

    /// Read a session via `drm3-rpc-pool` (automatic backoff & multi-RPC failover).
    pub async fn get_session(&self, session_id: [u8; 32]) -> Result<SessionInfo> {
        self.get_session_raw(session_id).await
    }

    pub async fn get_session_raw(&self, session_id: [u8; 32]) -> Result<SessionInfo> {
        use alloy::primitives::keccak256;

        let selector = &keccak256("getSession(bytes32)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&session_id);

        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let result = self.call_with_fallback(&tx, "getSession").await?;
        let (user, bid_id, stake, opened_at, ends_at, closed_at) =
            decode_raw_session_tuple(result.as_ref())?;

        // Closed historical sessions never need provider/model bid metadata —
        // skipping `getBid` cuts RPC calls in half on wallets with long histories.
        if !closed_at.is_zero() {
            return Ok(SessionInfo {
                id: session_id,
                user,
                provider: Address::ZERO,
                model_id: [0u8; 32],
                bid_id,
                stake,
                price_per_second: U256::ZERO,
                opened_at,
                ends_at,
                closed_at,
            });
        }

        self.enrich_session_with_bid(
            session_id, user, bid_id, stake, opened_at, ends_at, closed_at,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn enrich_session_with_bid(
        &self,
        session_id: [u8; 32],
        user: Address,
        bid_id: [u8; 32],
        stake: U256,
        opened_at: U256,
        ends_at: U256,
        closed_at: U256,
    ) -> Result<SessionInfo> {
        use alloy::primitives::keccak256;

        let selector_bid = &keccak256("getBid(bytes32)".as_bytes())[..4];
        let mut calldata_bid = Vec::with_capacity(4 + 32);
        calldata_bid.extend_from_slice(selector_bid);
        calldata_bid.extend_from_slice(&bid_id);

        let tx_bid = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata_bid).into());

        let result_bid = self.call_with_fallback(&tx_bid, "getBid").await?;
        let bid = decode_session_bid(&result_bid)?;
        let (provider, model_id, price_per_second) =
            (bid.provider, bid.modelId.0, bid.pricePerSecond);

        Ok(SessionInfo {
            id: session_id,
            user,
            provider,
            model_id,
            bid_id,
            stake,
            price_per_second,
            opened_at,
            ends_at,
            closed_at,
        })
    }

    /// Batch-fetch up to ~100 `getSession(bytes32)` reads in ONE `eth_call` via
    /// Base mainnet's canonical Multicall3 (`aggregate3`), routed through
    /// `drm3-rpc-pool`. Closed sessions return immediately with zero `getBid`
    /// calls; only open/expired sessions resolve bid metadata. Falls back to
    /// individual `get_session_raw` calls if Multicall3 fails.
    pub async fn get_sessions_multicall_chunk(
        &self,
        session_ids: &[[u8; 32]],
    ) -> Vec<([u8; 32], Result<SessionInfo>)> {
        use alloy::primitives::keccak256;
        use alloy::sol_types::SolCall;

        if session_ids.is_empty() {
            return Vec::new();
        }

        let multicall_addr = match Address::from_str(MULTICALL3_ADDRESS) {
            Ok(a) => a,
            Err(_) => return self.fallback_individual_sessions(session_ids).await,
        };

        let selector = &keccak256("getSession(bytes32)".as_bytes())[..4];
        let calls: Vec<IMulticall3::Call3> = session_ids
            .iter()
            .map(|sid| {
                let mut cd = Vec::with_capacity(4 + 32);
                cd.extend_from_slice(selector);
                cd.extend_from_slice(sid);
                IMulticall3::Call3 {
                    target: self.diamond_address,
                    allowFailure: true,
                    callData: Bytes::from(cd),
                }
            })
            .collect();

        let encoded = IMulticall3::aggregate3Call { calls }.abi_encode();
        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(multicall_addr)
            .input(Bytes::from(encoded).into());

        let raw = match self.call_with_fallback(&tx, "multicall3.getSession").await {
            Ok(r) => r,
            Err(e) => {
                tracing::debug!(
                    "Multicall3 batch ({} sessions) failed ({}); falling back to individual reads",
                    session_ids.len(),
                    e
                );
                return self.fallback_individual_sessions(session_ids).await;
            }
        };

        let decoded = match IMulticall3::aggregate3Call::abi_decode_returns(&raw, true) {
            Ok(r) if r.returnData.len() == session_ids.len() => r.returnData,
            Ok(_) | Err(_) => {
                tracing::debug!("Multicall3 decode mismatch; falling back to individual reads");
                return self.fallback_individual_sessions(session_ids).await;
            }
        };

        // First pass: decode all sessions, collect unique bid_ids for open sessions.
        enum DecodedRow {
            Closed(SessionInfo),
            Open {
                user: Address,
                bid_id: [u8; 32],
                stake: U256,
                opened_at: U256,
                ends_at: U256,
                closed_at: U256,
            },
            Err(Error),
        }

        let mut rows: Vec<([u8; 32], DecodedRow)> = Vec::with_capacity(session_ids.len());
        let mut unique_bids: Vec<[u8; 32]> = Vec::new();
        let mut seen_bids: std::collections::HashSet<[u8; 32]> = std::collections::HashSet::new();

        for (&sid, item) in session_ids.iter().zip(decoded.into_iter()) {
            if !item.success {
                rows.push((
                    sid,
                    DecodedRow::Err(Error::sdk(
                        "contract_call",
                        "Multicall3 inner getSession reverted",
                    )),
                ));
                continue;
            }
            match decode_raw_session_tuple(item.returnData.as_ref()) {
                Ok((user, bid_id, stake, opened_at, ends_at, closed_at)) => {
                    if !closed_at.is_zero() {
                        rows.push((
                            sid,
                            DecodedRow::Closed(SessionInfo {
                                id: sid,
                                user,
                                provider: Address::ZERO,
                                model_id: [0u8; 32],
                                bid_id,
                                stake,
                                price_per_second: U256::ZERO,
                                opened_at,
                                ends_at,
                                closed_at,
                            }),
                        ));
                    } else {
                        if seen_bids.insert(bid_id) {
                            unique_bids.push(bid_id);
                        }
                        rows.push((
                            sid,
                            DecodedRow::Open {
                                user,
                                bid_id,
                                stake,
                                opened_at,
                                ends_at,
                                closed_at,
                            },
                        ));
                    }
                }
                Err(e) => rows.push((sid, DecodedRow::Err(e))),
            }
        }

        // Batch-fetch all unique open-session bids in ONE Multicall3 `eth_call`.
        let bid_map = self.fetch_session_bids_multicall(&unique_bids).await;

        let mut out = Vec::with_capacity(rows.len());
        for (sid, row) in rows {
            match row {
                DecodedRow::Closed(info) => out.push((sid, Ok(info))),
                DecodedRow::Err(e) => out.push((sid, Err(e))),
                DecodedRow::Open {
                    user,
                    bid_id,
                    stake,
                    opened_at,
                    ends_at,
                    closed_at,
                } => {
                    if let Some(bid) = bid_map.get(&bid_id) {
                        out.push((
                            sid,
                            Ok(SessionInfo {
                                id: sid,
                                user,
                                provider: bid.provider,
                                model_id: bid.modelId.0,
                                bid_id,
                                stake,
                                price_per_second: bid.pricePerSecond,
                                opened_at,
                                ends_at,
                                closed_at,
                            }),
                        ));
                    } else {
                        let enriched = self
                            .enrich_session_with_bid(
                                sid, user, bid_id, stake, opened_at, ends_at, closed_at,
                            )
                            .await;
                        out.push((sid, enriched));
                    }
                }
            }
        }
        out
    }

    async fn fetch_session_bids_multicall(
        &self,
        bid_ids: &[[u8; 32]],
    ) -> std::collections::HashMap<[u8; 32], IMarketplace::Bid> {
        use alloy::primitives::keccak256;
        use alloy::sol_types::SolCall;

        let mut map = std::collections::HashMap::new();
        if bid_ids.is_empty() {
            return map;
        }
        let Ok(multicall_addr) = Address::from_str(MULTICALL3_ADDRESS) else {
            return map;
        };
        let selector = &keccak256("getBid(bytes32)".as_bytes())[..4];
        let calls: Vec<IMulticall3::Call3> = bid_ids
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
        let encoded = IMulticall3::aggregate3Call { calls }.abi_encode();
        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(multicall_addr)
            .input(Bytes::from(encoded).into());
        if let Ok(raw) = self.call_with_fallback(&tx, "multicall3.getBid").await {
            if let Ok(decoded) = IMulticall3::aggregate3Call::abi_decode_returns(&raw, true) {
                for (&bid_id, item) in bid_ids.iter().zip(decoded.returnData.into_iter()) {
                    if item.success {
                        if let Ok(bid) = decode_session_bid(item.returnData.as_ref()) {
                            map.insert(bid_id, bid);
                        }
                    }
                }
            }
        }
        map
    }

    async fn fallback_individual_sessions(
        &self,
        session_ids: &[[u8; 32]],
    ) -> Vec<([u8; 32], Result<SessionInfo>)> {
        let mut out = Vec::with_capacity(session_ids.len());
        for &sid in session_ids {
            let res = self.get_session_raw(sid).await;
            out.push((sid, res));
        }
        out
    }

    pub async fn get_total_sessions(&self, user: &str) -> Result<u64> {
        let addr = Address::from_str(user)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;

        let router = ISessionRouter::new(self.diamond_address, &self.provider);
        let result = router.getTotalSessions(addr).call().await.map_err(|e| {
            Error::sdk(
                "contract_call",
                format!("Failed to get total sessions: {}", e),
            )
        })?;

        Ok(result._0.try_into().unwrap_or(0))
    }
}

#[cfg(test)]
#[path = "bid_tests.rs"]
mod bid_tests;
