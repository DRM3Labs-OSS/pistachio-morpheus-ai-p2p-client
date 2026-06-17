//! Receipt record types: stored row + borrowed open/close inputs.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionReceipt {
    pub session_id: String,
    pub bid_id: String,
    pub provider: String,
    pub model_id: String,
    pub opened_at: u64,
    pub opened_tx_hash: String,
    pub opened_block: Option<u64>,
    pub chain_session_id: Option<String>,
    pub closed_at: Option<u64>,
    pub closed_tx_hash: Option<String>,
    pub closed_block: Option<u64>,
    pub price_per_second: String,
    pub stake_mor: String,
    pub ends_at: u64,
}

#[derive(Debug, Clone)]
pub struct OpenedReceipt<'a> {
    pub session_id: &'a str,
    pub chain_session_id: Option<&'a str>,
    pub bid_id: &'a str,
    pub provider: &'a str,
    pub model_id: &'a str,
    pub opened_at: u64,
    pub opened_tx_hash: &'a str,
    pub opened_block: Option<u64>,
    pub price_per_second: &'a str,
    pub stake_mor: &'a str,
    pub ends_at: u64,
}

#[derive(Debug, Clone)]
pub struct ClosedReceipt<'a> {
    pub chain_session_id: &'a str,
    pub closed_at: u64,
    pub closed_tx_hash: &'a str,
    pub closed_block: Option<u64>,
}
