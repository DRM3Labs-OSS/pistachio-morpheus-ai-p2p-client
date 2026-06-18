//! Lane statistics and claim-result types.

use crate::error::Error;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
pub struct LaneStats {
    pub active: usize,
    pub max: usize,
}

impl LaneStats {
    pub fn available(&self) -> bool {
        self.active < self.max
    }

    pub fn free(&self) -> usize {
        self.max.saturating_sub(self.active)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GlobalStats {
    pub active: usize,
    pub max: usize,
    pub by_model: HashMap<String, LaneStats>,
}

pub enum ClaimResult {
    Claimed {
        session_id: String,
        stats: LaneStats,
    },
    NoOpenLane {
        error: Error,
    },
}
