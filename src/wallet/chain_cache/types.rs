//! Session value types and the name/endpoint enricher used by the chain cache.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use alloy::primitives::{Address, U256};

#[derive(Debug, Clone)]
pub struct ChainSession {
    pub id: [u8; 32],
    pub provider: Address,
    pub model_id: [u8; 32],
    pub bid_id: [u8; 32],
    pub stake: U256,
    pub price_per_second: U256,
    pub opened_at: U256,
    pub ends_at: U256,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EnrichedSession {
    pub id_hex: String,
    pub provider_address: String,
    pub model_id_hex: String,
    pub model_name: String,
    pub bid_id_hex: String,
    pub stake_mor: f64,
    pub price_per_second: String,
    pub opened_at: u64,
    pub ends_at: u64,
    pub provider_endpoint: String,
    pub provider_blocked: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ModelSessionGroup {
    pub model_name: String,
    pub model_id_hex: String,
    pub sessions: Vec<EnrichedSession>,
    pub lane_count: usize,
    pub total_stake_mor: f64,
    pub provider_address: String,
    pub provider_endpoint: String,
    pub provider_blocked: bool,
}

#[derive(Debug, Clone)]
pub struct ChainSessionSnapshot {
    pub generation: u64,
    pub refreshed_at: SystemTime,
    pub partial: bool,
    pub active: Vec<ChainSession>,
    pub claimable: Vec<ChainSession>,
    pub enriched_active: Vec<EnrichedSession>,
    pub enriched_claimable: Vec<EnrichedSession>,
    pub by_model: Vec<ModelSessionGroup>,
    pub total_staked_mor: f64,
    pub total_reclaimable_mor: f64,
    pub active_count: usize,
    pub claimable_count: usize,
}

/// Resolver mapping provider addresses to `(endpoint, is_healthy)`.
pub type ProviderEndpointResolver = Box<dyn Fn(&str) -> (String, bool) + Send + Sync>;

/// Name + endpoint resolver, passed at refresh time.
/// Keeps chain_cache independent of MorpheusClient's type.
pub struct SessionEnricher {
    pub model_names: Arc<tokio::sync::RwLock<HashMap<String, String>>>,
    pub provider_endpoints: ProviderEndpointResolver,
    /// bid_id (hex) -> model_name from marketplace. The chain session's
    /// model_id is a registry index (not keccak256), so we resolve via bid.
    pub bid_model_names: Arc<tokio::sync::RwLock<HashMap<String, String>>>,
    /// bid_id (hex) -> provider endpoint from marketplace. The chain session's
    /// provider address may differ from the marketplace-registered address.
    pub bid_endpoints: Arc<tokio::sync::RwLock<HashMap<String, (String, String)>>>,
}
