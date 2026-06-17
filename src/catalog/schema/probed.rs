//! Schema 2: Probed/learned model data.
//!
//! This is runtime data observed through actual usage and testing.
//! It changes over time as we probe models and collect metrics.
//!
//! # AI Agent Instructions
//!
//! When probing models, collect these metrics:
//!
//! 1. **Health Status** - Send a simple request, categorize the result:
//!    - `healthy`: Response received, content valid
//!    - `degraded`: Response received but slow, intermittent errors
//!    - `broken`: No response, consistent errors
//!    - `unknown`: Not yet probed
//!
//! 2. **Success Rate** - Track (successes / total_requests)
//!    - Minimum 10 requests for statistical significance
//!    - Weight recent requests more heavily
//!
//! 3. **Latency** - Measure time from request sent to first token:
//!    - Store p50 and p95 for better distribution understanding
//!    - Exclude outliers (> 3 standard deviations)
//!
//! # Probing Strategy
//!
//! ```text
//! probe_model(model_id):
//!   1. Send simple prompt: "Say 'hello' and nothing else"
//!   2. Measure latency (first token time)
//!   3. Verify response contains expected content
//!   4. Repeat 3-5 times
//!   5. Calculate success_rate, avg_latency, p50, p95
//!   6. Classify health based on success_rate:
//!      - >= 95%: healthy
//!      - >= 50%: degraded
//!      - < 50%: broken
//! ```

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Health status based on probing results.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    /// Model is functioning well (>= 95% success rate)
    Healthy,
    /// Model has intermittent issues (50-95% success rate)
    Degraded,
    /// Model is non-functional (< 50% success rate)
    Broken,
    /// Model hasn't been probed yet
    Unknown,
}

impl HealthStatus {
    /// Classify health from success rate (0.0 - 1.0).
    pub fn from_success_rate(rate: f32) -> Self {
        if rate >= 0.95 {
            Self::Healthy
        } else if rate >= 0.50 {
            Self::Degraded
        } else {
            Self::Broken
        }
    }

    /// Check if model should be used for requests.
    pub fn is_usable(&self) -> bool {
        matches!(self, Self::Healthy | Self::Degraded | Self::Unknown)
    }

    /// Check if model should be included in load tests.
    pub fn is_testable(&self) -> bool {
        matches!(self, Self::Healthy | Self::Unknown)
    }
}

/// Probed model data - Schema Level 2.
///
/// This data is collected at runtime through probing and monitoring.
/// It should be updated regularly (every few minutes during active use).
///
/// # Storage Options
///
/// 1. **In-memory** (default): Lost on restart, fast
/// 2. **JSON file**: Persists, can be version controlled
/// 3. **SQLite**: Persists, queryable, good for time series
/// 4. **Redis**: Shared across instances, TTL support
///
/// # Update Frequency
///
/// - **Active probing**: Every 5 minutes for models in use
/// - **Background probing**: Every 30 minutes for all models
/// - **On-demand**: After errors or degraded performance
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProbedModel {
    /// Foreign key to StaticModel.id
    pub model_id: String,

    /// Current health status (derived from success_rate)
    pub health: HealthStatus,

    /// Success rate (0.0 - 1.0)
    /// Calculated from recent requests (last N or last T time window)
    pub success_rate: f32,

    /// Total requests observed
    pub total_requests: u32,

    /// Successful requests
    pub successful_requests: u32,

    /// Failed requests
    pub failed_requests: u32,

    /// Average latency in milliseconds (mean)
    pub avg_latency_ms: u32,

    /// P50 latency (median) - 50% of requests faster than this
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p50_latency_ms: Option<u32>,

    /// P95 latency - 95% of requests faster than this
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p95_latency_ms: Option<u32>,

    /// P99 latency - 99% of requests faster than this
    #[serde(skip_serializing_if = "Option::is_none")]
    pub p99_latency_ms: Option<u32>,

    /// Last time this model was probed (unix milliseconds)
    pub last_probed: u64,

    /// Last time a successful request was made (unix milliseconds)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_success: Option<u64>,

    /// Last error message observed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,

    /// Last error timestamp (unix milliseconds)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error_time: Option<u64>,

    /// Common error codes seen
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub error_codes: Vec<String>,

    /// Operational notes (human or AI written)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,

    /// Whether streaming works for this model
    #[serde(default = "default_true")]
    pub streaming_works: bool,

    /// Whether JSON mode works for this model
    #[serde(default = "default_true")]
    pub json_mode_works: bool,
}

fn default_true() -> bool {
    true
}

