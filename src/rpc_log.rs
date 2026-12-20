//! Global RPC call log.
//!
//! Ring buffer of recent Base-chain RPC calls. Clears on boot. Every call
//! through the contract clients (reads and writes, including fallback
//! attempts and failures) is recorded here.

use std::collections::VecDeque;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

const MAX_ENTRIES: usize = 2000;

#[derive(Debug, Clone, Serialize)]
pub struct RpcCallEntry {
    pub ts: u64,
    pub method: String,
    pub rpc_method: String,
    pub endpoint: String,
    pub latency_ms: u64,
    pub request_bytes: usize,
    pub response_bytes: usize,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

static LOG: std::sync::LazyLock<RwLock<VecDeque<RpcCallEntry>>> =
    std::sync::LazyLock::new(|| RwLock::new(VecDeque::with_capacity(MAX_ENTRIES)));

pub fn record(entry: RpcCallEntry) {
    let mut log = LOG.write().unwrap();
    if log.len() >= MAX_ENTRIES {
        log.pop_front();
    }
    log.push_back(entry);
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Debug, Clone, Serialize)]
pub struct LogPage {
    pub entries: Vec<RpcCallEntry>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
}

pub fn query(
    offset: usize,
    limit: usize,
    method: Option<&str>,
    endpoint: Option<&str>,
    errors_only: bool,
) -> LogPage {
    let log = LOG.read().unwrap();
    let filtered: Vec<&RpcCallEntry> = log
        .iter()
        .filter(|e| {
            if errors_only && e.ok {
                return false;
            }
            if let Some(m) = method {
                if !e.method.contains(m) && !e.rpc_method.contains(m) {
                    return false;
                }
            }
            if let Some(ep) = endpoint {
                if !e.endpoint.contains(ep) {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = filtered.len();
    let entries: Vec<RpcCallEntry> = filtered
        .into_iter()
        .skip(offset)
        .take(limit)
        .cloned()
        .collect();

    LogPage {
        entries,
        total,
        offset,
        limit,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EndpointStats {
    pub endpoint: String,
    pub total: usize,
    pub ok: usize,
    pub errors: usize,
    pub error_pct: f64,
    pub avg_latency_ms: u64,
    pub last_seen: u64,
    /// Machine-readable failure class derived from the most recent error
    /// string: quota_exhausted | rate_limited | blocked_method | timing_out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnosis: Option<String>,
    /// One-sentence operator hint for the failure class. This is what the
    /// landing screen and settings page show instead of a bare error count,
    /// so a dead Alchemy key says "your key is over quota", not "184/1092 OK".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

/// Classify an RPC error string into (diagnosis, operator hint).
fn classify_rpc_error(err: &str) -> Option<(&'static str, &'static str)> {
    let e = err.to_lowercase();
    if e.contains("monthly capacity") || e.contains("capacity limit") || e.contains("upgrade") {
        return Some((
            "quota_exhausted",
            "This endpoint's plan quota is used up. Remove it from your RPC list or upgrade the plan; free public endpoints can serve light use.",
        ));
    }
    if e.contains("usage limit")
        || e.contains("over rate limit")
        || e.contains("429")
        || e.contains("too many requests")
    {
        return Some((
            "rate_limited",
            "This endpoint is rate-limiting. Light reads may still work; staking and heavy use need a different endpoint.",
        ));
    }
    if e.contains("archive requests")
        || e.contains("personal token")
        || e.contains("403")
        || e.contains("forbidden")
    {
        return Some((
            "blocked_method",
            "This endpoint blocks methods Pistachio needs (e.g. transaction receipts). Use an endpoint that serves the full JSON-RPC surface.",
        ));
    }
    if e.contains("timed out") || e.contains("timeout") {
        return Some((
            "timing_out",
            "This endpoint is timing out. It may be overloaded; try another endpoint.",
        ));
    }
    None
}

pub fn endpoint_stats() -> Vec<EndpointStats> {
    let log = LOG.read().unwrap();
    let mut map: std::collections::HashMap<&str, (usize, usize, u64, u64)> =
        std::collections::HashMap::new();
    let mut last_errors: std::collections::HashMap<&str, (u64, &str)> =
        std::collections::HashMap::new();
    for e in log.iter() {
        let entry = map.entry(e.endpoint.as_str()).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        if e.ok {
            entry.1 += 1;
        }
        entry.2 += e.latency_ms;
        if e.ts > entry.3 {
            entry.3 = e.ts;
        }
        if let Some(err) = &e.error {
            let slot = last_errors.entry(e.endpoint.as_str()).or_insert((0, ""));
            if e.ts >= slot.0 {
                *slot = (e.ts, err.as_str());
            }
        }
    }
    let mut stats: Vec<EndpointStats> = map
        .into_iter()
        .map(|(ep, (total, ok, latency_sum, last_seen))| {
            let errors = total - ok;
            let last_error = last_errors.get(ep).map(|(_, s)| s.to_string());
            let classified = last_error.as_deref().and_then(classify_rpc_error);
            EndpointStats {
                endpoint: ep.to_string(),
                total,
                ok,
                errors,
                error_pct: if total > 0 {
                    (errors as f64 / total as f64) * 100.0
                } else {
                    0.0
                },
                avg_latency_ms: if total > 0 {
                    latency_sum / total as u64
                } else {
                    0
                },
                last_seen,
                diagnosis: classified.map(|(d, _)| d.to_string()),
                hint: classified.map(|(_, h)| h.to_string()),
                last_error: last_error.map(|s| s.chars().take(200).collect()),
            }
        })
        .collect();
    stats.sort_by(|a, b| {
        b.error_pct
            .partial_cmp(&a.error_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    stats
}
