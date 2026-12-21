use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct InFlightTracker {
    active: Mutex<HashSet<String>>,
}

impl Default for InFlightTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl InFlightTracker {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(HashSet::new()),
        }
    }

    pub async fn try_acquire(&self, session_id: &str) -> bool {
        let mut set = self.active.lock().await;
        set.insert(session_id.to_string())
    }

    pub async fn release(&self, session_id: &str) {
        let mut set = self.active.lock().await;
        set.remove(session_id);
    }

    pub async fn is_active(&self, session_id: &str) -> bool {
        let set = self.active.lock().await;
        set.contains(session_id)
    }

    pub async fn snapshot(&self) -> HashSet<String> {
        let set = self.active.lock().await;
        set.clone()
    }
}

pub struct InFlightGuard {
    tracker: Arc<InFlightTracker>,
    session_id: String,
    released: bool,
}

impl InFlightGuard {
    pub fn new(tracker: Arc<InFlightTracker>, session_id: String) -> Self {
        Self {
            tracker,
            session_id,
            released: false,
        }
    }

    pub async fn release(&mut self) {
        if !self.released {
            self.released = true;
            self.tracker.release(&self.session_id).await;
        }
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        if !self.released {
            self.released = true;
            let tracker = self.tracker.clone();
            let session_id = std::mem::take(&mut self.session_id);
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    tracker.release(&session_id).await;
                    tracing::warn!(
                        "Session {} inflight auto-released by drop guard",
                        &session_id[..session_id.len().min(12)]
                    );
                });
            }
        }
    }
}
