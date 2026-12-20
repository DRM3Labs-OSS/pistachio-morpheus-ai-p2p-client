use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ManagerState {
    Idle,
    Running,
    Paused,
    Error,
}

/// Allocation mode for stake plans
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AllocationMode {
    /// target_sessions is an absolute count
    #[default]
    Fixed,
    /// allocation_percent determines target dynamically based on MOR balance
    Percentage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanModelTarget {
    pub model_id: String,
    pub display_name: String,
    /// Used when mode=Fixed (absolute session count)
    pub target_sessions: u32,
    /// Used when mode=Percentage (0-100, determines target dynamically)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allocation_percent: Option<f64>,
    pub mor_per_session: f64,
    pub priority: u32,
    /// Minimum sessions to maintain even if percentage rounds to zero
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_sessions: Option<u32>,
    /// Preferred provider address (if set, sessions target this provider)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Preferred provider endpoint (if set, used for health checks)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StakePlan {
    pub id: String,
    pub name: String,
    pub targets: Vec<PlanModelTarget>,
    /// Allocation mode: Fixed (absolute counts) or Percentage (dynamic)
    #[serde(default)]
    pub mode: AllocationMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPlanStatus {
    pub model_id: String,
    pub display_name: String,
    pub priority: u32,
    pub target_sessions: u32,
    pub actual_sessions: u32,
    pub delta: i32,
    pub mor_committed: f64,
    pub mor_per_session: f64,
    pub mor_needed: f64,
    pub earliest_expiry: Option<u64>,
    pub next_action: Option<String>,
    pub failure_count: u32,
    pub paused: bool,
    /// Allocation mode for this model (from plan)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allocation_mode: Option<String>,
    /// Percentage allocation (if mode=percentage)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allocation_percent: Option<f64>,
    /// Dynamically computed target (equals target_sessions, but explicit for percentage mode)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computed_target: Option<u32>,
    /// MOR budget allocated to this model (for percentage mode)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_mor: Option<f64>,
    /// Configured minimum sessions
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_sessions: Option<u32>,
    /// Maximum sessions wallet can afford
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_affordable: Option<u32>,
    /// Preferred provider address (from plan target)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Preferred provider endpoint (from plan target)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanLogEntry {
    pub timestamp: u64,
    pub action: String,
    pub model_id: String,
    pub display_name: String,
    pub message: String,
    pub mor_amount: Option<f64>,
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlanTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub targets: Vec<PlanModelTarget>,
    #[serde(default)]
    pub mode: AllocationMode,
    #[serde(default)]
    pub group: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTarget {
    NeedsStaking,
    Satisfied,
    Overstaked,
    Paused,
    Failed,
}

impl ModelPlanStatus {
    pub fn target(&self) -> ModelTarget {
        if self.paused {
            return ModelTarget::Paused;
        }
        if self.failure_count >= 5 {
            return ModelTarget::Failed;
        }
        if self.delta > 0 {
            ModelTarget::NeedsStaking
        } else if self.delta < 0 {
            ModelTarget::Overstaked
        } else {
            ModelTarget::Satisfied
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanStatus {
    pub state: ManagerState,
    pub plan: Option<StakePlan>,
    pub model_statuses: Vec<ModelPlanStatus>,
    pub log: Vec<PlanLogEntry>,
    pub last_tick_at: u64,
    pub next_tick_at: u64,
    pub tick_interval_ms: u64,
}
