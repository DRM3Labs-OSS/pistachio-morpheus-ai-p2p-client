//! Guards, stats and handle types for `SessionManager`.
//!
//! Split out of `manager.rs` to keep that file focused on the manager itself.
//! All public types are re-exported from `manager` so external paths are
//! unchanged.

use super::manager::SessionManager;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Resumes background refresh when dropped. Held for the duration of a reclaim.
pub struct RefreshPauseGuard {
    pub(super) manager: Arc<SessionManager>,
}

impl Drop for RefreshPauseGuard {
    fn drop(&mut self) {
        self.manager.resume_refresh();
    }
}

pub struct SessionReleaseGuard {
    session_manager: Arc<SessionManager>,
    session_id: String,
    released: bool,
}

impl SessionReleaseGuard {
    pub fn new(session_manager: Arc<SessionManager>, session_id: String) -> Self {
        Self {
            session_manager,
            session_id,
            released: false,
        }
    }

    pub async fn release(&mut self) {
        if !self.released {
            self.released = true;
            self.session_manager.release(&self.session_id).await;
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }
}

impl Drop for SessionReleaseGuard {
    fn drop(&mut self) {
        if !self.released {
            self.released = true;
            let manager = self.session_manager.clone();
            let session_id = std::mem::take(&mut self.session_id);
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    manager.release(&session_id).await;
                    tracing::warn!(
                        "Session {} auto-released by drop guard (future cancelled/timed out)",
                        &session_id[..session_id.len().min(12)]
                    );
                });
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionManagerStats {
    pub total_sessions: usize,
    pub models: usize,
    pub sessions_by_model: std::collections::HashMap<String, usize>,
    pub refresh_running: bool,
    pub last_refresh: u64,
    pub next_refresh: u64,
    pub refresh_count: u64,
}

pub struct BackgroundRefreshHandle {
    pub(crate) refresh_running: Arc<AtomicBool>,
    pub(crate) _handle: tokio::task::JoinHandle<()>,
}

impl Drop for BackgroundRefreshHandle {
    fn drop(&mut self) {
        tracing::debug!("Stopping background session refresh");
        self.refresh_running.store(false, Ordering::SeqCst);
    }
}
