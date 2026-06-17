//! Catalog schemas - three-level architecture.
//!
//! # Schema Levels
//!
//! 1. **StaticModel** - Canonical model metadata from documentation.
//!    Fixed data: family, size, context length, capabilities.
//!    Source: model-catalog/catalogs/*.json
//!
//! 2. **ProbedModel** - Runtime observations from testing.
//!    Mutable data: health, latency, success rate, last seen.
//!    Source: probing, load tests, request history.
//!
//! 3. **WalletStake** - Wallet-specific stakes and capacity.
//!    Mutable data: sessions, lanes, capacity for THIS wallet.
//!    Source: router sessions API.
//!
//! # Foreign Key Relationships
//!
//! ```text
//! StaticModel.id ← ProbedModel.model_id ← WalletStake.model_id
//!       ↓                  ↓                     ↓
//!   (static)          (probed)              (wallet)
//! ```
//!
//! The `EnrichedModel` struct combines all three levels into a single view.

mod probed;
mod probed_metrics;
mod stake;
mod r#static;

pub use probed::{HealthStatus, ProbedModel};
pub use r#static::{
    Capability, ContextTier, ModelFamily, ModelMode, ModelSize, SpeedTier, StaticModel,
};
pub use stake::WalletStake;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Enriched model combining all three schema levels.
///
/// This is what the API returns and what filters operate on.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EnrichedModel {
    // === Identification (from static) ===
    /// Model ID (primary key)
    pub id: String,
    /// Human-readable display name
    pub display_name: String,

    // === Static metadata ===
    /// Model family (llama, qwen, mistral, etc.)
    pub family: ModelFamily,
    /// Model size category
    pub size: ModelSize,
    /// Parameter count in billions (if known)
    pub params_b: Option<f32>,
    /// Context window in tokens
    pub context_length: u32,
    /// Maximum output tokens
    pub max_output: u32,
    /// Model capabilities
    pub capabilities: Vec<Capability>,
    /// Supported modes
    pub modes: Vec<ModelMode>,
    /// Context tier classification
    pub context_tier: ContextTier,
    /// Speed tier classification
    pub speed_tier: SpeedTier,

    // === Probed data (optional - may not have probed yet) ===
    /// Current health status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<HealthStatus>,
    /// Success rate (0.0 - 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub success_rate: Option<f32>,
    /// Average latency in milliseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avg_latency_ms: Option<u32>,
    /// P50 latency
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p50_latency_ms: Option<u32>,
    /// P95 latency
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p95_latency_ms: Option<u32>,
    /// Last probed timestamp (unix millis)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_probed: Option<u64>,
    /// Operational notes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,

    // === Wallet stakes (optional - may not have stakes) ===
    /// Number of staked sessions for this wallet
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sessions: Option<u32>,
    /// Number of available lanes (concurrent capacity)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lanes: Option<u32>,
    /// Active lanes in use
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lanes_active: Option<u32>,
    /// Available lanes (lanes - lanes_active)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lanes_available: Option<u32>,
    /// Total stake amount (in MOR)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stake_amount: Option<f64>,
}

impl EnrichedModel {
    /// Create from static model only (no probed data, no stakes).
    pub fn from_static(s: &StaticModel) -> Self {
        Self {
            id: s.id.clone(),
            display_name: s.display_name.clone(),
            family: s.family.clone(),
            size: s.size.clone(),
            params_b: s.params_b,
            context_length: s.context_length,
            max_output: s.max_output,
            capabilities: s.capabilities.clone(),
            modes: s.modes.clone(),
            context_tier: s.context_tier.clone(),
            speed_tier: s.speed_tier.clone(),
            health: None,
            success_rate: None,
            avg_latency_ms: None,
            p50_latency_ms: None,
            p95_latency_ms: None,
            last_probed: None,
            note: None,
            sessions: None,
            lanes: None,
            lanes_active: None,
            lanes_available: None,
            stake_amount: None,
        }
    }

    /// Enrich with probed data.
    pub fn with_probed(mut self, p: &ProbedModel) -> Self {
        self.health = Some(p.health.clone());
        self.success_rate = Some(p.success_rate);
        self.avg_latency_ms = Some(p.avg_latency_ms);
        self.p50_latency_ms = p.p50_latency_ms;
        self.p95_latency_ms = p.p95_latency_ms;
        self.last_probed = Some(p.last_probed);
        self.note = p.note.clone();
        self
    }

    /// Enrich with wallet stake data.
    pub fn with_stake(mut self, w: &WalletStake) -> Self {
        self.sessions = Some(w.sessions);
        self.lanes = Some(w.lanes);
        self.lanes_active = Some(w.lanes_active);
        self.lanes_available = Some(w.lanes - w.lanes_active);
        self.stake_amount = w.stake_amount;
        self
    }

    /// Check if model has any available capacity.
    pub fn has_capacity(&self) -> bool {
        self.lanes_available.map(|l| l > 0).unwrap_or(false)
    }

    /// Check if model is healthy.
    pub fn is_healthy(&self) -> bool {
        matches!(
            self.health,
            Some(HealthStatus::Healthy) | Some(HealthStatus::Unknown) | None
        )
    }
}
