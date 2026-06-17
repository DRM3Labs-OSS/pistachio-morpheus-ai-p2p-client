use super::types::{ModelStats, ModelSummary};

pub(super) fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[idx.saturating_sub(1).min(sorted.len() - 1)]
}

pub(super) fn build_model_summary(r: &ModelStats) -> ModelSummary {
    let mut sorted = r.latencies.clone();
    sorted.sort();
    let elapsed = r.ended_at.duration_since(r.started_at).as_secs_f64();
    let elapsed_min = elapsed / 60.0;
    let total_tokens = r.prompt_tokens + r.completion_tokens;
    ModelSummary {
        model: r.model.clone(),
        provider: r.provider.clone(),
        requests: r.requests,
        successes: r.successes,
        failures: r.failures,
        success_rate: if r.requests > 0 {
            r.successes as f64 / r.requests as f64
        } else {
            0.0
        },
        prompt_tokens: r.prompt_tokens,
        completion_tokens: r.completion_tokens,
        total_tokens,
        avg_latency_ms: if !sorted.is_empty() {
            sorted.iter().sum::<u64>() / sorted.len() as u64
        } else {
            0
        },
        p50_ms: percentile(&sorted, 50.0),
        p95_ms: percentile(&sorted, 95.0),
        min_ms: sorted.first().copied().unwrap_or(0),
        max_ms: sorted.last().copied().unwrap_or(0),
        tokens_per_min: if elapsed_min > 0.0 {
            (total_tokens as f64 / elapsed_min) as u64
        } else {
            0
        },
        avg_tokens_per_request: if r.successes > 0 {
            total_tokens / r.successes as u64
        } else {
            0
        },
        elapsed_secs: elapsed,
        errors: r.errors.clone(),
    }
}

pub(super) fn chrono_format(epoch_secs: u64) -> String {
    let secs_per_day = 86400u64;
    let days = epoch_secs / secs_per_day;
    let time_secs = epoch_secs % secs_per_day;
    let h = time_secs / 3600;
    let m = (time_secs % 3600) / 60;
    let s = time_secs % 60;

    let mut y = 1970i64;
    let mut remaining = days;
    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if remaining < days_in_year {
            break;
        }
        remaining -= days_in_year;
        y += 1;
    }
    let months = [
        31,
        if is_leap(y) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut mo = 0usize;
    for &days_in_month in &months {
        if remaining < days_in_month {
            break;
        }
        remaining -= days_in_month;
        mo += 1;
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        mo + 1,
        remaining + 1,
        h,
        m,
        s
    )
}

pub(super) fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}
