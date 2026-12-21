use std::time::Instant;

use serde::{Deserialize, Serialize};

// ── JSON output schema ──────────────────────────────────────────────────────

#[derive(Serialize)]
pub(super) struct BenchmarkReport {
    pub version: String,
    pub timestamp: String,
    pub config: BenchmarkConfig,
    pub prompts: Vec<String>,
    pub claims: Vec<ClaimRecord>,
    pub requests: Vec<RequestRecord>,
    pub models: Vec<ModelSummary>,
    pub totals: Totals,
}

#[derive(Serialize)]
pub(super) struct BenchmarkConfig {
    pub url: String,
    pub max_tokens: u32,
    pub duration_secs: u64,
    pub timeout_ms: u64,
    pub lanes_per_model: String,
    pub delay_ms: u64,
    pub models_requested: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ClaimRecord {
    pub model: String,
    #[allow(dead_code)]
    pub claim_id: String,
    pub session_id: String,
    pub provider: String,
}

#[derive(Debug, Serialize)]
pub(super) struct RequestRecord {
    pub model: String,
    pub index: u32,
    pub status: String,
    pub latency_ms: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub prompt_bytes: usize,
    pub prompt_index: usize,
    pub content_preview: String,
    pub error: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ModelSummary {
    pub model: String,
    pub provider: String,
    pub requests: u32,
    pub successes: u32,
    pub failures: u32,
    pub success_rate: f64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub avg_latency_ms: u64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    pub min_ms: u64,
    pub max_ms: u64,
    pub tokens_per_min: u64,
    pub avg_tokens_per_request: u64,
    pub elapsed_secs: f64,
    pub errors: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct Totals {
    pub requests: u32,
    pub successes: u32,
    pub failures: u32,
    pub success_rate: f64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub avg_latency_ms: u64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    pub tokens_per_min: u64,
    pub avg_tokens_per_request: u64,
    pub elapsed_secs: f64,
    pub models_tested: usize,
    pub lanes_claimed: usize,
}

// ── Internal types ──────────────────────────────────────────────────────────

#[derive(Debug)]
pub(super) struct ModelStats {
    pub model: String,
    pub provider: String,
    #[allow(dead_code)]
    pub claim_id: String,
    pub requests: u32,
    pub successes: u32,
    pub failures: u32,
    pub latencies: Vec<u64>,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub errors: Vec<String>,
    pub request_log: Vec<RequestRecord>,
    pub started_at: Instant,
    pub ended_at: Instant,
}

#[derive(Deserialize)]
pub(super) struct ModelsResponse {
    pub data: Option<Vec<ModelEntry>>,
}

#[derive(Deserialize)]
pub(super) struct ModelEntry {
    pub id: String,
    pub lanes: Option<u32>,
    pub lanes_available: Option<u32>,
    pub sessions: Option<u32>,
}

#[derive(Deserialize)]
pub(super) struct ClaimResponse {
    pub claim_id: Option<String>,
    pub session_id: Option<String>,
    pub provider: Option<String>,
    pub error: Option<String>,
    pub message: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ChatResponse {
    pub choices: Option<Vec<ChatChoice>>,
    pub usage: Option<ChatUsage>,
}

#[derive(Deserialize)]
pub(super) struct ChatChoice {
    pub message: Option<ChatMessage>,
}

#[derive(Deserialize)]
pub(super) struct ChatMessage {
    pub content: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ChatUsage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
}

#[derive(Serialize)]
pub(super) struct ChatRequest<'a> {
    pub model: &'a str,
    pub messages: Vec<Message<'a>>,
    pub session_id: &'a str,
    pub max_tokens: u32,
    pub temperature: f32,
}

#[derive(Serialize)]
pub(super) struct Message<'a> {
    pub role: &'a str,
    pub content: &'a str,
}

pub(super) enum ChatResult {
    Ok {
        latency: u64,
        prompt_tokens: u64,
        completion_tokens: u64,
        content: String,
    },
    Err {
        latency: u64,
        error: String,
    },
}

// Make ClaimRecord cloneable for the vec
impl Clone for ClaimRecord {
    fn clone(&self) -> Self {
        ClaimRecord {
            model: self.model.clone(),
            claim_id: self.claim_id.clone(),
            session_id: self.session_id.clone(),
            provider: self.provider.clone(),
        }
    }
}
