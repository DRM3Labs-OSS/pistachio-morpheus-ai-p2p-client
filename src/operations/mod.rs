//! First-class async operation registry.
//!
//! Long-running multi-step work (reclaim expired sessions, stake, close, withdraw,
//! plan-switch) runs as a background task addressed by a ULID. The UI opens a
//! modal keyed to that id, polls status from `GET /admin/api/operations/:id`,
//! and tails live logs filtered by the same id via `/admin/ws/logs`
//! (tracing uses `trace_id == operation_id`).
//!
//! The registry is in-memory by design. If `pistachio serve` restarts mid-op
//! the client sees a 404, which is correct — there is no running op anymore.
//! A SQLite-backed variant can slot in next to `template_store` later.

use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

pub mod close;
mod close_provider;
pub mod reclaim;
mod reclaim_close;
mod reclaim_close_error;
mod reclaim_verify;
pub(crate) mod reclaim_helpers;
mod reclaim_prefetch;
pub mod stake;
mod types;
pub mod withdraw;

pub use types::{Operation, OperationKind, OperationProgress, OperationStatus, StartOutcome};

/// How long a finished op lingers in the registry before GC.
const GC_AFTER_SECS: i64 = 900; // 15 min

/// Thread-safe registry of operations.
#[derive(Clone, Default)]
pub struct OperationRegistry {
    inner: Arc<RwLock<HashMap<String, Operation>>>,
}

impl OperationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new operation and return its id.
    pub async fn start(&self, kind: OperationKind, total: u32) -> String {
        let op = Operation::new(kind, total, None);
        let id = op.id.clone();
        self.inner.write().await.insert(id.clone(), op);
        id
    }

    /// Register a scoped operation if one of the same kind is not already
    /// running for the same scope. The scope is normally a wallet address.
    pub async fn start_singleton(
        &self,
        kind: OperationKind,
        scope: &str,
        total: u32,
    ) -> StartOutcome {
        let mut map = self.inner.write().await;
        if let Some(existing) = map
            .values()
            .filter(|op| {
                op.kind == kind
                    && op.status == OperationStatus::Running
                    && op.scope.as_deref() == Some(scope)
            })
            .max_by(|a, b| a.started_at.cmp(&b.started_at))
        {
            return StartOutcome::AlreadyRunning(existing.id.clone());
        }

        let op = Operation::new(kind, total, Some(scope.to_string()));
        let id = op.id.clone();
        map.insert(id.clone(), op);
        StartOutcome::Started(id)
    }

    /// Apply a mutation to an operation. No-op if not present.
    pub async fn update<F>(&self, id: &str, f: F)
    where
        F: FnOnce(&mut Operation),
    {
        if let Some(op) = self.inner.write().await.get_mut(id) {
            f(op);
        }
    }

    /// Mark an op as Done with a final result payload.
    pub async fn complete(&self, id: &str, result: serde_json::Value) {
        self.update(id, |op| {
            op.status = OperationStatus::Done;
            op.finished_at = Some(Utc::now());
            op.progress.current = op.progress.total.max(op.progress.current);
            op.result = Some(result);
        })
        .await;
    }

    /// Mark an op as Failed with an error message.
    pub async fn fail(&self, id: &str, error: impl Into<String>) {
        self.update(id, |op| {
            op.status = OperationStatus::Failed;
            op.finished_at = Some(Utc::now());
            op.error = Some(error.into());
        })
        .await;
    }

    pub async fn get(&self, id: &str) -> Option<Operation> {
        self.gc().await;
        self.inner.read().await.get(id).cloned()
    }

    /// Active (Running) operations, newest first. Runs GC first to
    /// expire zombies so the UI never shows stale ops.
    pub async fn list_active(&self) -> Vec<Operation> {
        self.gc().await;
        let mut v: Vec<Operation> = self
            .inner
            .read()
            .await
            .values()
            .filter(|o| o.status == OperationStatus::Running)
            .cloned()
            .collect();
        v.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        v
    }

    /// Force-cancel all running operations. Used by the canary stop button
    /// and reset flows to clear zombie ops that will never complete.
    pub async fn cancel_all(&self) {
        let now = Utc::now();
        let mut map = self.inner.write().await;
        for op in map.values_mut() {
            if op.status == OperationStatus::Running {
                op.status = OperationStatus::Failed;
                op.finished_at = Some(now);
                op.error = Some("cancelled".into());
            }
        }
    }

    /// GC finished ops older than `GC_AFTER_SECS`. Also auto-expire
    /// running ops older than 5 minutes (zombie protection).
    async fn gc(&self) {
        let cutoff = Utc::now() - chrono::Duration::seconds(GC_AFTER_SECS);
        let zombie_cutoff = Utc::now() - chrono::Duration::seconds(600);
        let mut map = self.inner.write().await;
        for op in map.values_mut() {
            if op.status == OperationStatus::Running && op.started_at < zombie_cutoff {
                op.status = OperationStatus::Failed;
                op.finished_at = Some(Utc::now());
                op.error = Some("timed out".into());
            }
        }
        map.retain(|_, op| {
            if op.status == OperationStatus::Running {
                return true;
            }
            op.finished_at.map(|t| t >= cutoff).unwrap_or(true)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn start_then_complete_is_retrievable() {
        let reg = OperationRegistry::new();
        let id = reg.start(OperationKind::Reclaim, 3).await;

        let op = reg.get(&id).await.unwrap();
        assert_eq!(op.status, OperationStatus::Running);
        assert_eq!(op.progress.total, 3);

        reg.update(&id, |o| o.progress.current = 2).await;
        reg.complete(&id, serde_json::json!({"closedCount": 3}))
            .await;

        let op = reg.get(&id).await.unwrap();
        assert_eq!(op.status, OperationStatus::Done);
        assert_eq!(op.progress.current, 3);
        assert!(op.finished_at.is_some());
    }

    #[tokio::test]
    async fn fail_sets_error() {
        let reg = OperationRegistry::new();
        let id = reg.start(OperationKind::Reclaim, 1).await;
        reg.fail(&id, "chain down").await;
        let op = reg.get(&id).await.unwrap();
        assert_eq!(op.status, OperationStatus::Failed);
        assert_eq!(op.error.as_deref(), Some("chain down"));
    }

    #[tokio::test]
    async fn list_active_excludes_done() {
        let reg = OperationRegistry::new();
        let a = reg.start(OperationKind::Reclaim, 1).await;
        let _b = reg.start(OperationKind::WithdrawStakes, 1).await;
        reg.complete(&a, serde_json::json!({})).await;
        assert_eq!(reg.list_active().await.len(), 1);
    }

    #[tokio::test]
    async fn start_singleton_reuses_running_op_for_same_scope() {
        let reg = OperationRegistry::new();
        let first = reg
            .start_singleton(OperationKind::Reclaim, "0xwallet", 0)
            .await;
        let first_id = match first {
            StartOutcome::Started(id) => id,
            StartOutcome::AlreadyRunning(_) => panic!("first singleton call should start"),
        };

        let second = reg
            .start_singleton(OperationKind::Reclaim, "0xwallet", 0)
            .await;
        assert_eq!(second, StartOutcome::AlreadyRunning(first_id.clone()));

        reg.complete(&first_id, serde_json::json!({})).await;
        let third = reg
            .start_singleton(OperationKind::Reclaim, "0xwallet", 0)
            .await;
        assert!(matches!(third, StartOutcome::Started(_)));
    }

    #[tokio::test]
    async fn start_singleton_allows_different_scopes() {
        let reg = OperationRegistry::new();
        let a = reg
            .start_singleton(OperationKind::Reclaim, "0xwallet-a", 0)
            .await;
        let b = reg
            .start_singleton(OperationKind::Reclaim, "0xwallet-b", 0)
            .await;
        assert!(matches!(a, StartOutcome::Started(_)));
        assert!(matches!(b, StartOutcome::Started(_)));
        assert_eq!(reg.list_active().await.len(), 2);
    }
}
