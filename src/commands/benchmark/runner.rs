use std::time::{Duration, Instant};

use super::client::send_chat;
use super::types::{ChatResult, ModelStats, RequestRecord};

#[allow(clippy::too_many_arguments)]
pub(super) async fn hammer_model(
    client: &reqwest::Client,
    url: &str,
    label: String,
    model_for_request: String,
    claim_id: String,
    session_id: String,
    provider: String,
    prompts: &[&str],
    max_tokens: u32,
    duration: Duration,
    delay: Duration,
    timeout: Duration,
) -> ModelStats {
    let started_at = Instant::now();
    let mut stats = ModelStats {
        model: label.clone(),
        provider,
        claim_id,
        requests: 0,
        successes: 0,
        failures: 0,
        latencies: Vec::new(),
        prompt_tokens: 0,
        completion_tokens: 0,
        errors: Vec::new(),
        request_log: Vec::new(),
        started_at,
        ended_at: started_at,
    };

    let deadline = started_at + duration;
    let mut idx = 0usize;

    while Instant::now() < deadline {
        let prompt_index = idx % prompts.len();
        let prompt = prompts[prompt_index];
        idx += 1;
        stats.requests += 1;

        let result = send_chat(
            client,
            url,
            &model_for_request,
            &session_id,
            prompt,
            max_tokens,
            timeout,
        )
        .await;

        match result {
            ChatResult::Ok {
                latency,
                prompt_tokens,
                completion_tokens,
                content,
            } => {
                stats.successes += 1;
                stats.latencies.push(latency);
                stats.prompt_tokens += prompt_tokens;
                stats.completion_tokens += completion_tokens;
                let total_tok = prompt_tokens + completion_tokens;
                let preview: String = content.chars().take(30).collect();
                stats.request_log.push(RequestRecord {
                    model: label.clone(),
                    index: stats.requests,
                    status: "ok".to_string(),
                    latency_ms: latency,
                    prompt_tokens,
                    completion_tokens,
                    total_tokens: total_tok,
                    prompt_bytes: prompt.len(),
                    prompt_index,
                    content_preview: content.chars().take(80).collect(),
                    error: None,
                });
                let prompt_bytes = prompt.len();
                println!(
                    "  {}: req #{} OK {}ms [prompt={}tok/{}B, output={}tok, total={}tok] {}...",
                    label,
                    stats.requests,
                    latency,
                    prompt_tokens,
                    prompt_bytes,
                    completion_tokens,
                    total_tok,
                    preview
                );
            }
            ChatResult::Err { latency, error } => {
                stats.failures += 1;
                stats.request_log.push(RequestRecord {
                    model: label.clone(),
                    index: stats.requests,
                    status: "fail".to_string(),
                    latency_ms: latency,
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    total_tokens: 0,
                    prompt_bytes: prompt.len(),
                    prompt_index,
                    content_preview: String::new(),
                    error: Some(error.clone()),
                });
                if !stats.errors.contains(&error) {
                    stats.errors.push(error.clone());
                }
                println!(
                    "  {}: req #{} FAIL {}ms - {}",
                    label, stats.requests, latency, error
                );
            }
        }

        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
    }

    stats.ended_at = Instant::now();
    stats
}
