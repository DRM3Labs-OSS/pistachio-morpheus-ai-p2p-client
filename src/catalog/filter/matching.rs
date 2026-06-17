//! The `matches` predicate and ordinal comparison helpers.

use super::ModelFilter;
use crate::catalog::schema::{EnrichedModel, HealthStatus, ModelSize};

impl ModelFilter {
    /// Check if a model matches this filter.
    pub fn matches(&self, model: &EnrichedModel) -> bool {
        // Exact match short-circuits other filters
        if let Some(ref id) = self.model_id {
            return model.id == *id;
        }

        // Family filter (OR - any match)
        if !self.families.is_empty() && !self.families.contains(&model.family) {
            return false;
        }

        // Size range filter
        if let Some(ref min) = self.size_min {
            if !size_gte(&model.size, min) {
                return false;
            }
        }
        if let Some(ref max) = self.size_max {
            if !size_lte(&model.size, max) {
                return false;
            }
        }

        // Context length range
        if let Some(min) = self.context_min {
            if model.context_length < min {
                return false;
            }
        }
        if let Some(max) = self.context_max {
            if model.context_length > max {
                return false;
            }
        }

        // Capabilities (AND - all required)
        for cap in &self.capabilities {
            if !model.capabilities.contains(cap) {
                return false;
            }
        }

        // Modes (OR - any match)
        if !self.modes.is_empty() {
            let has_mode = self.modes.iter().any(|m| model.modes.contains(m));
            if !has_mode {
                return false;
            }
        }

        // Context tier (OR)
        if !self.context_tiers.is_empty() && !self.context_tiers.contains(&model.context_tier) {
            return false;
        }

        // Speed tier (OR)
        if !self.speed_tiers.is_empty() && !self.speed_tiers.contains(&model.speed_tier) {
            return false;
        }

        // Health filter
        if let Some(ref min_health) = self.health_min {
            let model_health = model.health.as_ref().unwrap_or(&HealthStatus::Unknown);
            if !health_gte(model_health, min_health) {
                return false;
            }
        }

        // Success rate filter
        if let Some(min_rate) = self.success_rate_min {
            if model.success_rate.unwrap_or(0.0) < min_rate {
                return false;
            }
        }

        // Latency filter
        if let Some(max_latency) = self.latency_max {
            if model.avg_latency_ms.unwrap_or(u32::MAX) > max_latency {
                return false;
            }
        }

        // Capacity filter
        if let Some(true) = self.has_capacity {
            if !model.has_capacity() {
                return false;
            }
        }

        // Lanes filter
        if let Some(min_lanes) = self.lanes_min {
            if model.lanes_available.unwrap_or(0) < min_lanes {
                return false;
            }
        }

        // Stakes filter
        if let Some(true) = self.has_stakes {
            if model.sessions.unwrap_or(0) == 0 {
                return false;
            }
        }

        true
    }
}

/// Size comparison (greater than or equal).
fn size_gte(a: &ModelSize, b: &ModelSize) -> bool {
    size_ordinal(a) >= size_ordinal(b)
}

/// Size comparison (less than or equal).
fn size_lte(a: &ModelSize, b: &ModelSize) -> bool {
    size_ordinal(a) <= size_ordinal(b)
}

/// Convert size to ordinal for comparison.
fn size_ordinal(size: &ModelSize) -> u8 {
    match size {
        ModelSize::Tiny => 0,
        ModelSize::Small => 1,
        ModelSize::Medium => 2,
        ModelSize::Large => 3,
        ModelSize::XLarge => 4,
        ModelSize::Massive => 5,
    }
}

/// Health comparison (greater than or equal).
fn health_gte(a: &HealthStatus, b: &HealthStatus) -> bool {
    health_ordinal(a) >= health_ordinal(b)
}

/// Convert health to ordinal for comparison.
fn health_ordinal(health: &HealthStatus) -> u8 {
    match health {
        HealthStatus::Broken => 0,
        HealthStatus::Degraded => 1,
        HealthStatus::Unknown => 2,
        HealthStatus::Healthy => 3,
    }
}
