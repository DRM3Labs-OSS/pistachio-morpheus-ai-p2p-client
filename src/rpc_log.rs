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
}

pub fn endpoint_stats() -> Vec<EndpointStats> {
    let log = LOG.read().unwrap();
    let mut map: std::collections::HashMap<&str, (usize, usize, u64, u64)> =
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
    }
    let mut stats: Vec<EndpointStats> = map
        .into_iter()
        .map(|(ep, (total, ok, latency_sum, last_seen))| {
            let errors = total - ok;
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
