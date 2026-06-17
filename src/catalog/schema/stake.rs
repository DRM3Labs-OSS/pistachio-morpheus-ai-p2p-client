//! Schema 3: Wallet-specific stakes and capacity.
//!
//! This is data specific to YOUR wallet's stakes on the MOR network.
//! It represents the capacity you have purchased/staked for each model.
//!
//! # AI Agent Instructions
//!
//! Wallet stakes come from the router's session API:
//!
//! ```text
//! GET /blockchain/sessions/user?user={wallet_address}&limit=200
//!
//! Response:
//! {
//!   "sessions": [
//!     {
//!       "Id": "0x...",
//!       "ModelAgentId": "0x...",      // Hash of model ID
//!       "User": "0x...",              // Wallet address
//!       "Provider": "0x...",
//!       "EndsAt": 1740000000,         // Unix timestamp
//!       ...
//!     }
//!   ]
//! }
//! ```
//!
//! # Mapping Sessions to Lanes
//!
//! Each session represents a "lane" of concurrent capacity for a model.
//! If you have 3 sessions for "llama-3.3-70b", you can run 3 concurrent
//! requests to that model without getting rate limited.
//!
//! # Update Frequency
//!
//! - On SDK startup: Fetch all sessions
//! - After stake operations: Refresh affected model
//! - Every 5 minutes: Background refresh
//! - On "no_open_lane" error: Refresh to verify

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Wallet stake data for a specific model - Schema Level 3.
///
/// This represents YOUR wallet's capacity for a model, not the global
/// capacity or other wallets' stakes.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WalletStake {
    /// Foreign key to StaticModel.id
    pub model_id: String,

    /// Number of staked sessions for this model
    pub sessions: u32,

    /// Total lanes (concurrent capacity) - usually equals sessions
    pub lanes: u32,

    /// Currently active/in-use lanes
    pub lanes_active: u32,

    /// Earliest session expiration (unix seconds)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earliest_expiry: Option<u64>,

    /// Latest session expiration (unix seconds)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_expiry: Option<u64>,

    /// Total MOR staked for this model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stake_amount: Option<f64>,

    /// Session IDs (blockchain hashes)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub session_ids: Vec<String>,

    /// Last time this data was fetched (unix milliseconds)
    pub last_fetched: u64,
}

impl WalletStake {
    /// Create a new wallet stake entry.
    pub fn new(model_id: &str) -> Self {
        Self {
            model_id: model_id.to_string(),
            sessions: 0,
            lanes: 0,
            lanes_active: 0,
            earliest_expiry: None,
            latest_expiry: None,
            stake_amount: None,
            session_ids: vec![],
            last_fetched: now_millis(),
        }
    }

    /// Add a session to this stake.
    pub fn add_session(&mut self, session_id: &str, expires_at: u64) {
        self.sessions += 1;
        self.lanes += 1;
        self.session_ids.push(session_id.to_string());

        // Track expiry range
        match self.earliest_expiry {
            None => self.earliest_expiry = Some(expires_at),
            Some(e) if expires_at < e => self.earliest_expiry = Some(expires_at),
            _ => {}
        }
        match self.latest_expiry {
            None => self.latest_expiry = Some(expires_at),
            Some(e) if expires_at > e => self.latest_expiry = Some(expires_at),
            _ => {}
        }
    }

    /// Check if there are available lanes.
    pub fn has_capacity(&self) -> bool {
        self.lanes > self.lanes_active
    }

    /// Get available lane count.
    pub fn available_lanes(&self) -> u32 {
        self.lanes.saturating_sub(self.lanes_active)
    }

    /// Claim a lane (mark as active).
    pub fn claim_lane(&mut self) -> bool {
        if self.has_capacity() {
            self.lanes_active += 1;
            true
        } else {
            false
        }
    }

    /// Release a lane (mark as available).
    pub fn release_lane(&mut self) {
        if self.lanes_active > 0 {
            self.lanes_active -= 1;
        }
    }

    /// Check if any sessions are expiring soon (within N seconds).
    pub fn expiring_soon(&self, within_secs: u64) -> bool {
        if let Some(earliest) = self.earliest_expiry {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            earliest <= now + within_secs
        } else {
            false
        }
    }

    /// Check if data is stale (older than max_age_ms).
    pub fn is_stale(&self, max_age_ms: u64) -> bool {
        now_millis() - self.last_fetched > max_age_ms
    }
}

/// Summary of all wallet stakes.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct _WalletStakeSummary {
    /// Wallet address
    pub address: String,

    /// Total sessions across all models
    pub total_sessions: u32,

    /// Total lanes across all models
    pub total_lanes: u32,

    /// Active lanes across all models
    pub active_lanes: u32,

    /// Available lanes across all models
    pub available_lanes: u32,

    /// Number of models with stakes
    pub models_with_stakes: usize,

    /// Last time stakes were fetched
    pub last_fetched: u64,
}

/// Get current time in milliseconds.
fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}
