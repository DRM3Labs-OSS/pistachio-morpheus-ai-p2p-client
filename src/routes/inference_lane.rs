//! Per-API-key concurrent lane tracking for inference requests.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::http::StatusCode;
use axum::Json;
use tokio::sync::RwLock;

/// Tracks in-flight lane claims per API key. Shared across all requests.
#[derive(Default)]
pub struct KeyLaneTracker {
    in_flight: RwLock<HashMap<String, Arc<AtomicUsize>>>,
}

impl KeyLaneTracker {
    pub async fn try_acquire(&self, key_id: &str, quota: i64) -> Option<KeyLaneGuard> {
        let existing = {
            let map = self.in_flight.read().await;
            map.get(key_id).cloned()
        };
        let counter = match existing {
            Some(c) => c,
            None => {
                let mut map = self.in_flight.write().await;
                map.entry(key_id.to_string())
                    .or_insert_with(|| Arc::new(AtomicUsize::new(0)))
                    .clone()
            }
        };

        let current = counter.fetch_add(1, Ordering::SeqCst);
        if current >= quota as usize {
            counter.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(KeyLaneGuard { counter })
    }
}

/// RAII guard that decrements the per-key in-flight count on drop.
pub struct KeyLaneGuard {
    counter: Arc<AtomicUsize>,
}

impl Drop for KeyLaneGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(crate) async fn try_acquire_lane_quota(
    tracker: &Arc<KeyLaneTracker>,
    auth: &crate::access::Identity,
) -> Result<Option<KeyLaneGuard>, (StatusCode, Json<serde_json::Value>)> {
    if let (Some(key_id), Some(quota)) = (&auth.key_id, auth.lane_quota) {
        match tracker.try_acquire(key_id, quota).await {
            Some(guard) => Ok(Some(guard)),
            None => Err((
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error": {
                        "message": format!("Lane quota exceeded. This key can hold at most {} concurrent requests.", quota),
                        "type": "rate_limit_error",
                        "code": "lane_quota_exceeded"
                    }
                })),
            )),
        }
    } else {
        Ok(None)
    }
}
