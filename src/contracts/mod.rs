//! Direct smart contract interactions on Base.
//!
//! No proxy. No router service. Just Rust + blockchain.
//!
//! ## Module layout
//!
//! - [`abi`] — Solidity interface definitions (sol! macros), constants
//! - [`diamond`] — Read-only Diamond/Marketplace contract interactions
//! - [`signing`] — SigningContractClient (write operations: sessions, staking, approvals)
//! - [`mor_token`] — MOR ERC-20 documentation anchor

pub mod abi;
mod balance;
mod bids;
mod close;
pub mod diamond;
#[cfg(test)]
mod diamond_tests;
mod marketplace;
mod model;
pub mod mor_token;
pub mod multicall;
mod open;
pub mod signing;
mod withdraw;

use alloy::primitives::{Address, U256};

use crate::error::{Error, Result};

// ── Contract addresses ──────────────────────────────────────────────────────

/// Diamond contract address on Base mainnet
/// Updated to the correct Diamond MarketPlace Contract on Base
pub const DIAMOND_ADDRESS: &str = "0x6aBE1d282f72B474E54527D93b979A4f64d3030a";

/// MOR ERC-20 token address on Base mainnet
pub const MOR_TOKEN_ADDRESS: &str = "0x7431aDa8a591C955a994a21710752EF9b882b8e3";

// ── Re-exports ──────────────────────────────────────────────────────────────
// Everything that was previously accessible via `use crate::contracts::*`

pub use diamond::ContractClient;
pub use signing::SigningContractClient;

// ── Shared types ────────────────────────────────────────────────────────────

/// Provider info from blockchain
#[derive(Debug, Clone)]
pub struct ProviderInfo {
    pub address: Address,
    pub stake: U256,
    pub endpoint: String,
    pub is_active: bool,
}

/// Session info from blockchain
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub id: [u8; 32],
    pub user: Address,
    pub provider: Address,
    pub model_id: [u8; 32],
    pub bid_id: [u8; 32],
    pub stake: U256,
    pub price_per_second: U256,
    pub opened_at: U256,
    pub ends_at: U256,
    pub closed_at: U256,
}

/// Bid info from blockchain
#[derive(Debug, Clone)]
pub struct BidInfo {
    pub id: [u8; 32],
    pub provider: Address,
    pub model_id: [u8; 32],
    pub price_per_second: U256,
    pub is_active: bool,
}

/// Model info from blockchain
#[derive(Debug, Clone)]
pub struct ModelInfo {
    pub id: [u8; 32],
    pub name: String,
    pub owner: Address,
    pub stake: U256,
    pub is_active: bool,
}

// ── Helper functions ────────────────────────────────────────────────────────

/// Helper function to convert model name to bytes32
/// Model names are stored as keccak256 hash of the name
pub fn model_name_to_id(name: &str) -> [u8; 32] {
    use sha3::{Digest, Keccak256};
    let mut hasher = Keccak256::new();
    hasher.update(name.as_bytes());
    let result = hasher.finalize();
    let mut id = [0u8; 32];
    id.copy_from_slice(&result);
    id
}

/// Helper function to parse hex string to bytes32
pub fn hex_to_bytes32(hex: &str) -> Result<[u8; 32]> {
    let hex = hex.strip_prefix("0x").unwrap_or(hex);
    let bytes =
        hex::decode(hex).map_err(|e| Error::config(format!("Invalid hex string: {}", e)))?;
    if bytes.len() != 32 {
        return Err(Error::config(format!(
            "Expected 32 bytes, got {}",
            bytes.len()
        )));
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    Ok(arr)
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[tokio::test]
    async fn test_contract_addresses() {
        assert!(Address::from_str(DIAMOND_ADDRESS).is_ok());
        assert!(Address::from_str(MOR_TOKEN_ADDRESS).is_ok());
    }

    #[test]
    fn test_model_name_to_id() {
        let id = model_name_to_id("llama-3.3-70b");
        assert_eq!(id.len(), 32);
    }

    #[test]
    fn test_hex_to_bytes32() {
        let hex = "0x1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
        let result = hex_to_bytes32(hex);
        assert!(result.is_ok());
    }
}
