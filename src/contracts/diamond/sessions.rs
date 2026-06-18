//! Session reads on the Diamond: enumerate, decode (typed + raw), count.

use crate::error::{Error, Result};
use alloy::primitives::{Address, Bytes, U256};
use std::str::FromStr;

use crate::contracts::abi::*;
use crate::contracts::SessionInfo;

use super::{parse_bounded_usize, ContractClient, MAX_ARRAY_ITEMS};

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

    pub async fn get_session(&self, session_id: [u8; 32]) -> Result<SessionInfo> {
        let router = ISessionRouter::new(self.diamond_address, &self.provider);
        let session = router
            .getSession(session_id.into())
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get session: {}", e)))?;

        let marketplace = IMarketplace::new(self.diamond_address, &self.provider);
        let bid = marketplace
            .getBid(session._0.bidId)
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get bid: {}", e)))?;

        Ok(SessionInfo {
            id: session_id,
            user: session._0.user,
            provider: bid._0.provider,
            model_id: bid._0.modelId.0,
            bid_id: session._0.bidId.0,
            stake: session._0.stake,
            price_per_second: bid._0.pricePerSecond,
            opened_at: U256::from(session._0.openedAt),
            ends_at: U256::from(session._0.endsAt),
            closed_at: U256::from(session._0.closedAt),
        })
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
        let data = result.as_ref();

        if data.len() < 288 {
            return Err(Error::sdk(
                "parse_error",
                format!(
                    "Session data too short: {} bytes (need at least 288)",
                    data.len()
                ),
            ));
        }

        tracing::trace!(
            "Session raw data ({} bytes):\n  [32-64] user: {}\n  [64-96] bidId: {}\n  [96-128] stake: {}\n  [224-256] openedAt: {}\n  [256-288] endsAt: {}",
            data.len(),
            hex::encode(&data[32..64]),
            hex::encode(&data[64..96]),
            hex::encode(&data[96..128]),
            hex::encode(&data[224..256]),
            hex::encode(&data[256..288])
        );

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

        tracing::debug!(
            "Parsed session from raw: user={:?}, bidId=0x{}..., stake={}, openedAt={}, endsAt={}",
            user,
            hex::encode(&bid_id[..4]),
            stake,
            opened_at,
            ends_at
        );

        let selector_bid = &keccak256("getBid(bytes32)".as_bytes())[..4];
        let mut calldata_bid = Vec::with_capacity(4 + 32);
        calldata_bid.extend_from_slice(selector_bid);
        calldata_bid.extend_from_slice(&bid_id);

        let tx_bid = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata_bid).into());

        let result_bid = self.call_with_fallback(&tx_bid, "getBid").await?;
        let bid_data = result_bid.as_ref();

        let (provider, model_id, price_per_second) = if bid_data.len() >= 128 {
            let provider = Address::from_slice(&bid_data[44..64]);
            let mut model_id = [0u8; 32];
            model_id.copy_from_slice(&bid_data[64..96]);
            let price = U256::from_be_slice(&bid_data[96..128]);
            (provider, model_id, price)
        } else {
            tracing::warn!("Bid data too short: {} bytes", bid_data.len());
            (Address::ZERO, [0u8; 32], U256::ZERO)
        };

        tracing::debug!(
            "Parsed bid from raw: provider={:?}, modelId=0x{}..., pricePerSecond={}",
            provider,
            hex::encode(&model_id[..4]),
            price_per_second
        );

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
