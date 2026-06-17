use std::time::SystemTime;

use super::stats::{build_model_summary, chrono_format, percentile};
use super::types::{
    BenchmarkConfig, BenchmarkReport, ClaimRecord, ModelStats, ModelSummary, RequestRecord, Totals,
};

pub(super) fn build_json_report(
    results: &mut [ModelStats],
    claim_records: &[ClaimRecord],
    url: &str,
    max_tokens: u32,
    duration_secs: u64,
    timeout_ms: u64,
    delay_ms: u64,
    lanes_per_model: &str,
    models_requested: Option<String>,
    prompts: &[&str],
    total_lanes: usize,
) -> BenchmarkReport {
    let total_duration = results
        .iter()
        .map(|r| r.ended_at.duration_since(r.started_at).as_secs_f64())
        .fold(0.0f64, f64::max);

    let model_summaries: Vec<ModelSummary> = results.iter().map(build_model_summary).collect();

    let mut all_requests: Vec<RequestRecord> = Vec::new();
    for r in results.iter_mut() {
        all_requests.append(&mut r.request_log);
    }

    let total_reqs: u32 = model_summaries.iter().map(|m| m.requests).sum();
    let total_ok: u32 = model_summaries.iter().map(|m| m.successes).sum();
    let total_fail: u32 = model_summaries.iter().map(|m| m.failures).sum();
    let total_prompt: u64 = model_summaries.iter().map(|m| m.prompt_tokens).sum();
    let total_completion: u64 = model_summaries.iter().map(|m| m.completion_tokens).sum();
    let total_tokens = total_prompt + total_completion;
    let mut all_lat: Vec<u64> = all_requests
        .iter()
        .filter(|r| r.status == "ok")
        .map(|r| r.latency_ms)
        .collect();
    all_lat.sort();

    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| {
            let secs = d.as_secs();
            let naive = chrono_format(secs);
            naive
        })
        .unwrap_or_default();

    BenchmarkReport {
        version: env!("CARGO_PKG_VERSION").to_string(),
        timestamp,
        config: BenchmarkConfig {
            url: url.to_string(),
            max_tokens,
            duration_secs,
            timeout_ms,
            lanes_per_model: lanes_per_model.to_string(),
            delay_ms,
            models_requested,
        },
        prompts: prompts.iter().map(|p| p.to_string()).collect(),
        claims: claim_records.to_vec(),
        requests: all_requests,
        models: model_summaries,
        totals: Totals {
            requests: total_reqs,
            successes: total_ok,
            failures: total_fail,
            success_rate: if total_reqs > 0 {
                total_ok as f64 / total_reqs as f64
            } else {
                0.0
            },
            prompt_tokens: total_prompt,
            completion_tokens: total_completion,
            total_tokens,
            avg_latency_ms: if !all_lat.is_empty() {
                all_lat.iter().sum::<u64>() / all_lat.len() as u64
            } else {
                0
            },
            p50_ms: percentile(&all_lat, 50.0),
            p95_ms: percentile(&all_lat, 95.0),
            tokens_per_min: if total_duration > 0.0 {
                (total_tokens as f64 / (total_duration / 60.0)) as u64
            } else {
                0
            },
            avg_tokens_per_request: if total_ok > 0 {
                total_tokens / total_ok as u64
            } else {
                0
            },
            elapsed_secs: total_duration,
            models_tested: results.len(),
            lanes_claimed: total_lanes,
        },
    }
}
