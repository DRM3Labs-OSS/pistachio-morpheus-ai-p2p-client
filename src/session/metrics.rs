use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::Instant;

/// Rolling window of request outcomes for a session
#[derive(Debug, Clone)]
pub struct SessionMetrics {
    pub session_id: String,
    pub model_id: String,
    pub success_count: u32,
    pub failure_count: u32,
    pub total_latency_ms: u64,
    pub request_count: u32,
    pub last_used: Option<Instant>,
    pub last_success: Option<Instant>,
    pub last_failure: Option<Instant>,
    pub consecutive_failures: u32,
    // Token stats for provider report (close receipt)
    pub total_completion_tokens: u32,
    pub total_prompt_tokens: u32,
    pub total_provider_ms: u64,
}

impl SessionMetrics {
    pub fn new(session_id: String, model_id: String) -> Self {
        Self {
            session_id,
            model_id,
            success_count: 0,
            failure_count: 0,
            total_latency_ms: 0,
            request_count: 0,
            last_used: None,
            last_success: None,
            last_failure: None,
            consecutive_failures: 0,
            total_completion_tokens: 0,
            total_prompt_tokens: 0,
            total_provider_ms: 0,
        }
    }

    pub fn record_success(&mut self, latency_ms: u64) {
        self.success_count += 1;
        self.request_count += 1;
        self.total_latency_ms += latency_ms;
        self.last_used = Some(Instant::now());
        self.last_success = Some(Instant::now());
        self.consecutive_failures = 0;
    }

    /// Record token usage from a successful inference response
    pub fn record_tokens(&mut self, completion_tokens: u32, prompt_tokens: u32, provider_ms: u64) {
        self.total_completion_tokens += completion_tokens;
        self.total_prompt_tokens += prompt_tokens;
        self.total_provider_ms += provider_ms;
    }

    /// Average tokens per second (scaled by 1000 for contract format)
    pub fn tps_scaled_1000(&self) -> u32 {
        if self.total_provider_ms == 0 || self.total_completion_tokens == 0 {
            return 0;
        }
        let tps = self.total_completion_tokens as f64 / (self.total_provider_ms as f64 / 1000.0);
        (tps * 1000.0) as u32
    }

    /// Average time to first token in ms (approximated as avg provider latency)
    pub fn ttft_ms(&self) -> u32 {
        if self.success_count == 0 {
            return 0;
        }
        (self.total_latency_ms / self.success_count as u64) as u32
    }

    pub fn record_failure(&mut self) {
        self.failure_count += 1;
        self.request_count += 1;
        self.last_used = Some(Instant::now());
        self.last_failure = Some(Instant::now());
        self.consecutive_failures += 1;
    }

    pub fn success_rate(&self) -> f64 {
        if self.request_count == 0 {
            1.0 // Assume good until proven otherwise
        } else {
            self.success_count as f64 / self.request_count as f64
        }
    }

    pub fn avg_latency_ms(&self) -> f64 {
        if self.success_count == 0 {
            0.0
        } else {
            self.total_latency_ms as f64 / self.success_count as f64
        }
    }

    /// Composite score for session ranking
    /// Higher is better
    pub fn performance_score(&self) -> f64 {
        let success_weight = 0.7;
        let latency_weight = 0.3;

        let success_score = self.success_rate();

        // Normalize latency: 0-5000ms mapped to 1.0-0.0
        let latency_score = if self.avg_latency_ms() == 0.0 {
            0.5 // Unknown, neutral
        } else {
            (1.0 - (self.avg_latency_ms() / 5000.0).min(1.0)).max(0.0)
        };

        success_weight * success_score + latency_weight * latency_score
    }

    /// Check if session is circuit-broken (too many consecutive failures)
    pub fn is_circuit_broken(&self) -> bool {
        self.consecutive_failures >= 3
    }
}

/// Thread-safe metrics store
#[derive(Debug, Clone)]
pub struct MetricsStore {
    metrics: Arc<RwLock<HashMap<String, SessionMetrics>>>,
}

impl MetricsStore {
    pub fn new() -> Self {
        Self {
            metrics: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn get_or_create(&self, session_id: &str, model_id: &str) -> SessionMetrics {
        let mut metrics = self.metrics.write().unwrap();
        metrics
            .entry(session_id.to_string())
            .or_insert_with(|| SessionMetrics::new(session_id.to_string(), model_id.to_string()))
            .clone()
    }

    pub fn record_success(&self, session_id: &str, model_id: &str, latency_ms: u64) {
        let mut metrics = self.metrics.write().unwrap();
        let entry = metrics
            .entry(session_id.to_string())
            .or_insert_with(|| SessionMetrics::new(session_id.to_string(), model_id.to_string()));
        entry.record_success(latency_ms);
    }

    pub fn record_tokens(
        &self,
        session_id: &str,
        model_id: &str,
        completion_tokens: u32,
        prompt_tokens: u32,
        provider_ms: u64,
    ) {
        let mut metrics = self.metrics.write().unwrap();
        let entry = metrics
            .entry(session_id.to_string())
            .or_insert_with(|| SessionMetrics::new(session_id.to_string(), model_id.to_string()));
        entry.record_tokens(completion_tokens, prompt_tokens, provider_ms);
    }

    pub fn record_failure(&self, session_id: &str, model_id: &str) {
        let mut metrics = self.metrics.write().unwrap();
        let entry = metrics
            .entry(session_id.to_string())
            .or_insert_with(|| SessionMetrics::new(session_id.to_string(), model_id.to_string()));
        entry.record_failure();
    }

    pub fn get_metrics(&self, session_id: &str) -> Option<SessionMetrics> {
        let metrics = self.metrics.read().unwrap();
        metrics.get(session_id).cloned()
    }

    pub fn get_all_for_model(&self, model_id: &str) -> Vec<SessionMetrics> {
        let metrics = self.metrics.read().unwrap();
        metrics
            .values()
            .filter(|m| m.model_id == model_id)
            .cloned()
            .collect()
    }
}

impl Default for MetricsStore {
    fn default() -> Self {
        Self::new()
    }
}
