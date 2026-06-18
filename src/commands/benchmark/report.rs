use super::stats::{build_model_summary, percentile};
use super::types::ModelStats;

pub(super) fn format_report(
    results: &[ModelStats],
    url: &str,
    duration_secs: u64,
    timeout_ms: u64,
    max_tokens: u32,
    total_lanes: usize,
    model_count: usize,
) {
    let total_duration = results
        .iter()
        .map(|r| r.ended_at.duration_since(r.started_at).as_secs_f64())
        .fold(0.0f64, f64::max);

    let lanes_per = if model_count > 0 {
        total_lanes / model_count
    } else {
        0
    };

    println!();
    println!("{}", "=".repeat(88));
    println!("PISTACHIO BENCHMARK REPORT");
    println!("{}", "=".repeat(88));
    println!("Target:    {}", url);
    println!(
        "Duration:  {}s configured, {:.1}s actual",
        duration_secs, total_duration
    );
    println!("Timeout:   {}ms per request", timeout_ms);
    println!("Config:    max_tokens={}", max_tokens);
    println!("Models:    {}", model_count);
    println!("Lanes:     {} total ({} per model)", total_lanes, lanes_per);
    println!();

    println!(
        "{:<24} {:>6} {:>5} {:>6} {:>7} {:>8} {:>8} {:>9} {:>8}",
        "Model", "Reqs", "OK", "Fail", "Rate", "p50ms", "p95ms", "tok/min", "AvgLat"
    );
    println!("{}", "-".repeat(88));

    for r in results {
        let s = build_model_summary(r);
        let rate = format!("{}%", (s.success_rate * 100.0) as u32);
        let avg_lat = if s.avg_latency_ms > 0 {
            format!("{}ms", s.avg_latency_ms)
        } else {
            "-".to_string()
        };
        let name: String = r.model.chars().take(23).collect();

        println!(
            "{:<24} {:>6} {:>5} {:>6} {:>7} {:>8} {:>8} {:>9} {:>8}",
            name,
            r.requests,
            r.successes,
            r.failures,
            rate,
            s.p50_ms,
            s.p95_ms,
            s.tokens_per_min,
            avg_lat,
        );
    }

    let total_reqs: u32 = results.iter().map(|r| r.requests).sum();
    let total_ok: u32 = results.iter().map(|r| r.successes).sum();
    let total_fail: u32 = results.iter().map(|r| r.failures).sum();
    let mut all_lat: Vec<u64> = results.iter().flat_map(|r| r.latencies.clone()).collect();
    all_lat.sort();
    let total_tokens: u64 = results
        .iter()
        .map(|r| r.prompt_tokens + r.completion_tokens)
        .sum();
    let total_prompt: u64 = results.iter().map(|r| r.prompt_tokens).sum();
    let total_completion: u64 = results.iter().map(|r| r.completion_tokens).sum();
    let total_rate = if total_reqs > 0 {
        format!("{}%", (total_ok as f64 / total_reqs as f64 * 100.0) as u32)
    } else {
        "N/A".to_string()
    };
    let total_avg_lat = if !all_lat.is_empty() {
        format!("{}ms", all_lat.iter().sum::<u64>() / all_lat.len() as u64)
    } else {
        "-".to_string()
    };

    println!("{}", "-".repeat(88));
    println!(
        "{:<24} {:>6} {:>5} {:>6} {:>7} {:>8} {:>8} {:>9} {:>8}",
        "TOTAL",
        total_reqs,
        total_ok,
        total_fail,
        total_rate,
        percentile(&all_lat, 50.0),
        percentile(&all_lat, 95.0),
        if total_duration > 0.0 {
            (total_tokens as f64 / (total_duration / 60.0)) as u64
        } else {
            0
        },
        total_avg_lat,
    );

    let avg_tok_per_req = if total_ok > 0 {
        total_tokens / total_ok as u64
    } else {
        0
    };
    println!(
        "\n  Tokens: {} prompt + {} completion = {} total",
        total_prompt, total_completion, total_tokens
    );
    println!("  Avg tokens/request: {}", avg_tok_per_req);

    println!("\nPER-MODEL BREAKDOWN:");
    let mut ranked: Vec<&ModelStats> = results.iter().filter(|r| r.requests > 0).collect();
    ranked.sort_by(|a, b| {
        let rate_a = a.successes as f64 / a.requests.max(1) as f64;
        let rate_b = b.successes as f64 / b.requests.max(1) as f64;
        rate_b
            .partial_cmp(&rate_a)
            .unwrap()
            .then(b.successes.cmp(&a.successes))
    });

    for r in &ranked {
        let s = build_model_summary(r);
        let req_per_min = if s.elapsed_secs > 0.0 {
            format!("{:.1}", r.successes as f64 / (s.elapsed_secs / 60.0))
        } else {
            "0".to_string()
        };
        println!("  {}", r.model);
        println!(
            "    Success: {}/{} ({}%)  |  Avg latency: {}ms  |  Avg tok/req: {}  |  Throughput: {} req/min",
            r.successes, r.requests, (s.success_rate * 100.0) as u32, s.avg_latency_ms, s.avg_tokens_per_request, req_per_min
        );
        if !r.latencies.is_empty() {
            println!(
                "    Latency: min={}ms  p50={}ms  p95={}ms  max={}ms",
                s.min_ms, s.p50_ms, s.p95_ms, s.max_ms,
            );
        }
    }

    if let Some(lead) = ranked.first() {
        let s = build_model_summary(lead);
        println!(
            "\n  LEADING MODEL: {} - {}% success, {} completions, {} avg tok/req",
            lead.model,
            (s.success_rate * 100.0) as u32,
            lead.successes,
            s.avg_tokens_per_request
        );
    }

    let errors: Vec<&String> = results.iter().flat_map(|r| r.errors.iter()).collect();
    if !errors.is_empty() {
        let mut unique: Vec<&String> = Vec::new();
        for e in &errors {
            if !unique.contains(e) {
                unique.push(e);
            }
        }
        println!("\nErrors:");
        for e in unique.iter().take(10) {
            println!("  - {}", &e[..e.len().min(100)]);
        }
    }
    println!("{}", "=".repeat(88));
}
