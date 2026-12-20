use crate::error::{Error, Result};
use alloy::primitives::{Address, Bytes, U256};
use std::str::FromStr;

use super::abi::{IMulticall3, MULTICALL3_ADDRESS};
use super::diamond::ContractClient;

/// Atomic wallet balance snapshot fetched in a single Multicall3 `eth_call`.
#[derive(Debug, Clone, Copy)]
pub struct AtomicWalletBalances {
    pub eth_wei: Option<U256>,
    pub mor_wei: U256,
    pub on_hold_available_wei: U256,
    pub on_hold_locked_wei: U256,
    pub partial: bool,
}

impl ContractClient {
    /// Fetch ETH balance, MOR ERC-20 balance, and Diamond 24h stakes-on-hold in
    /// ONE Multicall3 `aggregate3` call (routed through `drm3-rpc-pool` + read
    /// cache). Falls back to individual pooled reads if Multicall3 fails.
    pub async fn get_wallet_balances_atomic(&self, address: &str) -> Result<AtomicWalletBalances> {
        use alloy::primitives::keccak256;
        use alloy::rpc::types::TransactionRequest;
        use alloy::sol_types::SolCall;

        let addr = Address::from_str(address)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;

        if let Ok(mc_addr) = Address::from_str(MULTICALL3_ADDRESS) {
            let eth_cd = IMulticall3::getEthBalanceCall { addr }.abi_encode();

            let bal_sel = &keccak256("balanceOf(address)".as_bytes())[..4];
            let mut mor_cd = Vec::with_capacity(36);
            mor_cd.extend_from_slice(bal_sel);
            mor_cd.extend_from_slice(addr.into_word().as_slice());

            let hold_sel = &keccak256("getUserStakesOnHold(address,uint8)".as_bytes())[..4];
            let mut hold_cd = Vec::with_capacity(68);
            hold_cd.extend_from_slice(hold_sel);
            hold_cd.extend_from_slice(addr.into_word().as_slice());
            let mut session_type = [0u8; 32];
            session_type[31] = 255;
            hold_cd.extend_from_slice(&session_type);

            let calls = vec![
                IMulticall3::Call3 {
                    target: mc_addr,
                    allowFailure: true,
                    callData: Bytes::from(eth_cd),
                },
                IMulticall3::Call3 {
                    target: self.mor_token_address,
                    allowFailure: true,
                    callData: Bytes::from(mor_cd),
                },
                IMulticall3::Call3 {
                    target: self.diamond_address,
                    allowFailure: true,
                    callData: Bytes::from(hold_cd),
                },
            ];
            let encoded = IMulticall3::aggregate3Call { calls }.abi_encode();
            let tx = TransactionRequest::default()
                .to(mc_addr)
                .input(Bytes::from(encoded).into());

            if let Ok(raw) = self
                .call_with_fallback(&tx, "multicall3.walletBalances")
                .await
            {
                if let Ok(decoded) = IMulticall3::aggregate3Call::abi_decode_returns(&raw, true) {
                    if decoded.returnData.len() == 3 && decoded.returnData[1].success {
                        let eth_item = &decoded.returnData[0];
                        let mor_item = &decoded.returnData[1];
                        let hold_item = &decoded.returnData[2];

                        if mor_item.returnData.len() >= 32 {
                            let eth_wei = if eth_item.success && eth_item.returnData.len() >= 32 {
                                Some(U256::from_be_slice(&eth_item.returnData[..32]))
                            } else {
                                None
                            };
                            let mor_wei = U256::from_be_slice(&mor_item.returnData[..32]);
                            let (on_hold_available_wei, on_hold_locked_wei, partial) =
                                if hold_item.success && hold_item.returnData.len() >= 64 {
                                    (
                                        U256::from_be_slice(&hold_item.returnData[0..32]),
                                        U256::from_be_slice(&hold_item.returnData[32..64]),
                                        false,
                                    )
                                } else {
                                    (U256::ZERO, U256::ZERO, true)
                                };
                            return Ok(AtomicWalletBalances {
                                eth_wei,
                                mor_wei,
                                on_hold_available_wei,
                                on_hold_locked_wei,
                                partial,
                            });
                        }
                    }
                }
            }
        }

        // Fallback to individual pooled reads.
        let mor_wei = self.get_mor_balance(address).await?;
        let eth_wei = self.get_eth_balance(address).await.ok();
        let (on_hold_available_wei, on_hold_locked_wei, partial) =
            match self.get_user_stakes_on_hold_for(address).await {
                Ok((a, l)) => (a, l, false),
                Err(_) => (U256::ZERO, U256::ZERO, true),
            };
        Ok(AtomicWalletBalances {
            eth_wei,
            mor_wei,
            on_hold_available_wei,
            on_hold_locked_wei,
            partial,
        })
    }

    /// Fetch native ETH balance through `drm3-rpc-pool` + read cache so rate
    /// limits and transient single-RPC errors fail over cleanly instead of
    /// reporting 0.
    pub async fn get_eth_balance(&self, address: &str) -> Result<U256> {
        let addr = Address::from_str(address)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;
        let params = serde_json::json!([format!("{:#x}", addr), "latest"]);
        let pool = self.active_pool();
        let val = self
            .read_cache
            .call_through(&pool, "eth_getBalance", params)
            .await
            .map_err(|e| {
                Error::sdk("eth_balance", format!("Failed to check ETH balance: {}", e))
            })?;
        let hex_str = val.as_str().ok_or_else(|| {
            Error::sdk("eth_balance", "Unexpected non-hex eth_getBalance response")
        })?;
        let trimmed = hex_str.trim_start_matches("0x");
        if trimmed.is_empty() {
            return Ok(U256::ZERO);
        }
        U256::from_str_radix(trimmed, 16)
            .map_err(|e| Error::sdk("eth_balance", format!("Invalid hex ETH balance: {}", e)))
    }

    pub async fn get_mor_balance(&self, address: &str) -> Result<U256> {
        use alloy::primitives::keccak256;
        use alloy::rpc::types::TransactionRequest;

        let addr = Address::from_str(address)
            .map_err(|e| Error::config(format!("Invalid address: {}", e)))?;
        let selector = &keccak256("balanceOf(address)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(addr.into_word().as_slice());

        let tx = TransactionRequest::default()
            .to(self.mor_token_address)
            .input(Bytes::from(calldata).into());

        let result = self.call_with_fallback(&tx, "balanceOf").await?;
        if result.len() < 32 {
            return Err(Error::sdk(
                "parse_error",
                format!("balanceOf response too short: {} bytes", result.len()),
            ));
        }
        Ok(U256::from_be_slice(&result[..32]))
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
