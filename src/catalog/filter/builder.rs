//! Builder-pattern constructors for `ModelFilter`.

use super::ModelFilter;
use crate::catalog::schema::{
    Capability, ContextTier, HealthStatus, ModelFamily, ModelMode, ModelSize, SpeedTier,
};

impl ModelFilter {
    /// Create an empty filter (matches all models).
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a filter for exact model ID match.
    pub fn exact(model_id: &str) -> Self {
        Self {
            model_id: Some(model_id.to_string()),
            ..Default::default()
        }
    }

    /// Filter by model family.
    pub fn family(mut self, family: ModelFamily) -> Self {
        self.families.push(family);
        self
    }

    /// Filter by multiple families.
    pub fn families(mut self, families: Vec<ModelFamily>) -> Self {
        self.families.extend(families);
        self
    }

    /// Filter by minimum size.
    pub fn size_min(mut self, size: ModelSize) -> Self {
        self.size_min = Some(size);
        self
    }

    /// Filter by maximum size.
    pub fn size_max(mut self, size: ModelSize) -> Self {
        self.size_max = Some(size);
        self
    }

    /// Filter by minimum context length.
    pub fn context_min(mut self, tokens: u32) -> Self {
        self.context_min = Some(tokens);
        self
    }

    /// Filter by maximum context length.
    pub fn context_max(mut self, tokens: u32) -> Self {
        self.context_max = Some(tokens);
        self
    }

    /// Require a capability.
    pub fn capability(mut self, cap: Capability) -> Self {
        self.capabilities.push(cap);
        self
    }

    /// Require multiple capabilities.
    pub fn capabilities(mut self, caps: Vec<Capability>) -> Self {
        self.capabilities.extend(caps);
        self
    }

    /// Require a mode.
    pub fn mode(mut self, mode: ModelMode) -> Self {
        self.modes.push(mode);
        self
    }

    /// Filter by context tier.
    pub fn context_tier(mut self, tier: ContextTier) -> Self {
        self.context_tiers.push(tier);
        self
    }

    /// Filter by speed tier.
    pub fn speed_tier(mut self, tier: SpeedTier) -> Self {
        self.speed_tiers.push(tier);
        self
    }

    /// Require minimum health status.
    pub fn health_min(mut self, health: HealthStatus) -> Self {
        self.health_min = Some(health);
        self
    }

    /// Require minimum success rate.
    pub fn success_rate_min(mut self, rate: f32) -> Self {
        self.success_rate_min = Some(rate);
        self
    }

    /// Require maximum latency.
    pub fn latency_max(mut self, ms: u32) -> Self {
        self.latency_max = Some(ms);
        self
    }

    /// Require available capacity.
    pub fn has_capacity(mut self, required: bool) -> Self {
        self.has_capacity = Some(required);
        self
    }

    /// Require minimum available lanes.
    pub fn lanes_min(mut self, lanes: u32) -> Self {
        self.lanes_min = Some(lanes);
        self
    }

    /// Require stakes (sessions).
    pub fn has_stakes(mut self, required: bool) -> Self {
        self.has_stakes = Some(required);
        self
    }

    /// Check if this filter is an exact model ID match.
    pub fn is_exact(&self) -> bool {
        self.model_id.is_some()
    }
}
