//! Paged queries and per-provider aggregate stats over the TCP log buffer.

use serde::Serialize;

use super::types::{ErrorClass, TcpLogEntry};
use super::LOG;

#[derive(Debug, Clone, Serialize)]
pub struct TcpLogPage {
    pub entries: Vec<TcpLogEntry>,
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
    error_class: Option<&str>,
) -> TcpLogPage {
    let log = LOG.read().unwrap();
    let filtered: Vec<&TcpLogEntry> = log
        .iter()
        .filter(|e| {
            if errors_only && e.ok {
                return false;
            }
            if let Some(m) = method {
                if !e.method.contains(m) {
                    return false;
                }
            }
            if let Some(ep) = endpoint {
                if !e.endpoint.contains(ep) {
                    return false;
                }
            }
            if let Some(ec) = error_class {
                let class_str = e
                    .error_class
                    .as_ref()
                    .map(|c| format!("{:?}", c).to_lowercase())
                    .unwrap_or_default();
                if !class_str.contains(&ec.to_lowercase()) {
                    return false;
                }
            }
            true
        })
        .collect();

    let total = filtered.len();
    let entries: Vec<TcpLogEntry> = filtered
        .into_iter()
        .rev()
        .skip(offset)
        .take(limit)
        .cloned()
        .collect();

    TcpLogPage {
        entries,
        total,
        offset,
        limit,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TcpProviderStats {
    pub endpoint: String,
    pub total: usize,
    pub ok: usize,
    pub errors: usize,
    pub capacity_rejections: usize,
    pub timeouts: usize,
    pub avg_connect_ms: u64,
    pub avg_total_ms: u64,
    pub last_seen: u64,
}

pub fn provider_stats() -> Vec<TcpProviderStats> {
    let log = LOG.read().unwrap();
    type ProviderAgg = (usize, usize, usize, usize, u64, u64, u64);
    let mut map: std::collections::HashMap<&str, ProviderAgg> = std::collections::HashMap::new();

    for e in log.iter() {
        let entry = map
            .entry(e.endpoint.as_str())
            .or_insert((0, 0, 0, 0, 0, 0, 0));
        entry.0 += 1; // total
        if e.ok {
            entry.1 += 1; // ok
        }
        if e.error_class == Some(ErrorClass::NoCapacity) {
            entry.2 += 1; // capacity_rejections
        }
        if e.error_class == Some(ErrorClass::ConnectTimeout)
            || e.error_class == Some(ErrorClass::ReadTimeout)
        {
            entry.3 += 1; // timeouts
        }
        entry.4 += e.connect_ms; // sum connect_ms
        entry.5 += e.total_ms; // sum total_ms
        if e.ts > entry.6 {
            entry.6 = e.ts; // last_seen
        }
    }

    let mut stats: Vec<TcpProviderStats> = map
        .into_iter()
        .map(
            |(ep, (total, ok, cap, timeouts, connect_sum, total_sum, last_seen))| {
                TcpProviderStats {
                    endpoint: ep.to_string(),
                    total,
                    ok,
                    errors: total - ok,
                    capacity_rejections: cap,
                    timeouts,
                    avg_connect_ms: if total > 0 {
                        connect_sum / total as u64
                    } else {
                        0
                    },
                    avg_total_ms: if total > 0 {
                        total_sum / total as u64
                    } else {
                        0
                    },
                    last_seen,
                }
            },
        )
        .collect();

    stats.sort_by(|a, b| b.total.cmp(&a.total));
    stats
}
