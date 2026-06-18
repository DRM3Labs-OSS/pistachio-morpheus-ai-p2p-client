//! Value types for the operation registry: kinds, status, progress, the
//! `Operation` record and the `start_singleton` outcome. Split out of `mod.rs`
//! so the registry logic stays focused.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    Reclaim,
    CloseSingle,
    WithdrawStakes,
    StakeSession,
    PlanSwitch,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationProgress {
    pub current: u32,
    pub total: u32,
}

/// A single running or recently completed operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operation {
    pub id: String,
    pub kind: OperationKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    pub status: OperationStatus,
    pub started_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    pub progress: OperationProgress,
    /// The terminal payload. Shape depends on `kind`. Must embed an
    /// `authoritative_state` block on success so the UI has one thing to read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Operation {
    pub(super) fn new(kind: OperationKind, total: u32, scope: Option<String>) -> Self {
        Self {
            id: ulid::Ulid::new().to_string(),
            kind,
            scope,
            status: OperationStatus::Running,
            started_at: Utc::now(),
            finished_at: None,
            progress: OperationProgress { current: 0, total },
            result: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartOutcome {
    Started(String),
    AlreadyRunning(String),
}
