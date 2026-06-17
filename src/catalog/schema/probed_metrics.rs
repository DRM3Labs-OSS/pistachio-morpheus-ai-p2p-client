//! Runtime metric recording for [`ProbedModel`].

use super::probed::{HealthStatus, ProbedModel};

impl ProbedModel {
    /// Create a new probed model with unknown status.
    pub fn new(model_id: &str) -> Self {
        Self {
            model_id: model_id.to_string(),
            health: HealthStatus::Unknown,
            success_rate: 0.0,
            total_requests: 0,
            successful_requests: 0,
            failed_requests: 0,
            avg_latency_ms: 0,
            p50_latency_ms: None,
            p95_latency_ms: None,
            p99_latency_ms: None,
            last_probed: 0,
            last_success: None,
            last_error: None,
            last_error_time: None,
            error_codes: vec![],
            note: None,
            streaming_works: true,
            json_mode_works: true,
        }
    }

    /// Record a successful request.
    pub fn record_success(&mut self, latency_ms: u32) {
        self.total_requests += 1;
        self.successful_requests += 1;
        self.update_latency(latency_ms);
        self.update_success_rate();
        self.last_success = Some(now_millis());
        self.last_probed = now_millis();
    }

    /// Record a failed request.
    pub fn record_failure(&mut self, error: &str) {
        self.total_requests += 1;
        self.failed_requests += 1;
        self.update_success_rate();
        self.last_error = Some(error.to_string());
        self.last_error_time = Some(now_millis());
        self.last_probed = now_millis();

        // Extract error code if present
        if let Some(code) = extract_error_code(error) {
            if !self.error_codes.contains(&code) {
                self.error_codes.push(code);
            }
        }
    }

    /// Update success rate and health status.
    fn update_success_rate(&mut self) {
        if self.total_requests > 0 {
            self.success_rate = self.successful_requests as f32 / self.total_requests as f32;
            self.health = HealthStatus::from_success_rate(self.success_rate);
        }
    }

    /// Update latency metrics (simple running average for now).
    fn update_latency(&mut self, latency_ms: u32) {
        if self.successful_requests == 1 {
            self.avg_latency_ms = latency_ms;
        } else {
            // Exponential moving average
            let alpha = 0.2;
            self.avg_latency_ms =
                (alpha * latency_ms as f32 + (1.0 - alpha) * self.avg_latency_ms as f32) as u32;
        }
    }

    /// Check if model needs re-probing (stale data).
    pub fn needs_probing(&self, max_age_ms: u64) -> bool {
        if self.last_probed == 0 {
            return true;
        }
        now_millis() - self.last_probed > max_age_ms
    }
}

/// Get current time in milliseconds.
fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// Extract error code from error message.
fn extract_error_code(error: &str) -> Option<String> {
    // Look for HTTP status codes
    if error.contains("HTTP 429") {
        return Some("429".to_string());
    }
    if error.contains("HTTP 400") {
        return Some("400".to_string());
    }
    if error.contains("HTTP 500") {
        return Some("500".to_string());
    }
    if error.contains("HTTP 503") {
        return Some("503".to_string());
    }
    if error.contains("provider not found") {
        return Some("provider_not_found".to_string());
    }
    if error.contains("timeout") {
        return Some("timeout".to_string());
    }
    None
}
