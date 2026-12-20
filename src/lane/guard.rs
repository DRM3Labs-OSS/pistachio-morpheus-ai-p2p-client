//! RAII guard that releases a claimed lane on drop unless explicitly kept.

use std::sync::Arc;

use super::LaneManager;

pub struct LaneGuard {
    manager: Arc<LaneManager>,
    model: String,
    claimed: bool,
}

impl LaneGuard {
    pub fn new(manager: &Arc<LaneManager>, model: String) -> Self {
        Self {
            manager: Arc::clone(manager),
            model,
            claimed: false,
        }
    }

    pub fn new_claimed(manager: &Arc<LaneManager>, model: String) -> Self {
        Self {
            manager: Arc::clone(manager),
            model,
            claimed: true,
        }
    }

    /// Release the lane synchronously (awaited) and disarm the drop guard.
    pub async fn release(&mut self) {
        if !self.claimed {
            self.claimed = true;
            self.manager.release(&self.model).await;
        }
    }
}

impl Drop for LaneGuard {
    fn drop(&mut self) {
        if !self.claimed {
            self.claimed = true;
            let manager = Arc::clone(&self.manager);
            let model = self.model.clone();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    manager.release(&model).await;
                });
            }
        }
    }
}
