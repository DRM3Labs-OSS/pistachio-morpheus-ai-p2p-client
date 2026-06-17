//! Catalog filtering DSL.
//!
//! Allows filtering models by any combination of properties from
//! the three schema levels: static, probed, and wallet.
//!
//! # AI Agent Instructions
//!
//! ## Basic Usage
//!
//! ```rust,ignore
//! // Filter by exact model ID (backward compatible)
//! let filter = ModelFilter::exact("llama-3.3-70b");
//!
//! // Filter by family
//! let filter = ModelFilter::new().family(ModelFamily::Llama);
//!
//! // Filter by multiple criteria
//! let filter = ModelFilter::new()
//!     .family(ModelFamily::Llama)
//!     .size_min(ModelSize::Large)
//!     .context_min(64000)
//!     .capability(Capability::Code)
//!     .health_min(HealthStatus::Healthy)
//!     .has_capacity(true);
//! ```
//!
//! ## Filter Semantics
//!
//! - All criteria are AND-ed together (model must match ALL)
//! - Lists (families, capabilities) are OR-ed (model must match ANY)
//! - Ranges (context_min/max) are inclusive
//! - `has_capacity` requires wallet stakes to be loaded
//!
//! ## Selection Strategy
//!
//! After filtering, use a selection strategy:
//!
//! - `SelectionStrategy::First`: First matching model
//! - `SelectionStrategy::Random`: Random from matches
//! - `SelectionStrategy::Fastest`: Lowest latency
//! - `SelectionStrategy::MostCapacity`: Most available lanes
//! - `SelectionStrategy::HealthFirst`: Healthiest first

mod builder;
mod matching;

use super::schema::{Capability, ContextTier, ModelFamily, ModelMode, ModelSize, SpeedTier};
use super::schema::HealthStatus;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Filter criteria for model selection.
///
/// All fields are optional. Only specified fields are applied as filters.
/// Multiple specified fields are AND-ed together.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ModelFilter {
    // === Exact match (backward compatible) ===
    /// Exact model ID - if specified, other filters are ignored
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,

    // === Static metadata filters ===
    /// Filter by model families (OR - any of these)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub families: Vec<ModelFamily>,

    /// Minimum size (inclusive)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_min: Option<ModelSize>,

    /// Maximum size (inclusive)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_max: Option<ModelSize>,

    /// Minimum context length in tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_min: Option<u32>,

    /// Maximum context length in tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_max: Option<u32>,

    /// Required capabilities (AND - must have ALL)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<Capability>,

    /// Required modes (OR - must support ANY)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<ModelMode>,

    /// Context tier filter
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context_tiers: Vec<ContextTier>,

    /// Speed tier filter
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speed_tiers: Vec<SpeedTier>,

    // === Probed data filters ===
    /// Minimum health status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_min: Option<HealthStatus>,

    /// Minimum success rate (0.0 - 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub success_rate_min: Option<f32>,

    /// Maximum average latency in ms
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_max: Option<u32>,

    /// Require streaming support
    #[serde(skip_serializing_if = "Option::is_none")]
    pub streaming: Option<bool>,

    /// Require JSON mode support
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json_mode: Option<bool>,

    // === Wallet stake filters ===
    /// Require available capacity
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_capacity: Option<bool>,

    /// Minimum available lanes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lanes_min: Option<u32>,

    /// Exclude models without stakes (no sessions)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_stakes: Option<bool>,
}

/// Selection strategy for choosing from filtered models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SelectionStrategy {
    /// First matching model (deterministic)
    First,
    /// Random selection from matches
    #[default]
    Random,
    /// Lowest latency model
    Fastest,
    /// Most available capacity
    MostCapacity,
    /// Healthiest model first
    HealthFirst,
    /// Round-robin across matches
    RoundRobin,
}

/// Result of filter preview (HEAD request).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FilterPreview {
    /// Number of models matching the filter
    pub count: usize,
    /// Model IDs that match
    pub model_ids: Vec<String>,
    /// Whether any matches have available capacity
    pub has_capacity: bool,
    /// Total available lanes across matches
    pub total_lanes_available: u32,
    /// Filter that was applied
    pub filter: ModelFilter,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::schema::Capability;

    #[test]
    fn test_exact_filter() {
        let filter = ModelFilter::exact("llama-3.3-70b");
        assert!(filter.is_exact());
    }

    #[test]
    fn test_builder_pattern() {
        let filter = ModelFilter::new()
            .family(ModelFamily::Llama)
            .size_min(ModelSize::Large)
            .capability(Capability::Code)
            .has_capacity(true);

        assert_eq!(filter.families, vec![ModelFamily::Llama]);
        assert_eq!(filter.size_min, Some(ModelSize::Large));
        assert!(filter.capabilities.contains(&Capability::Code));
        assert_eq!(filter.has_capacity, Some(true));
    }
}
