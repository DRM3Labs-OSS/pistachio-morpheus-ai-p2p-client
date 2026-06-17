//! MOR-RPC TCP connection log.
//!
//! Ring buffer of provider TCP interactions. Per-phase timing, raw
//! request/response bytes, capacity rejection codes. Clears on boot.
//!
//! Entry types live in `types`, paged/aggregate reads in `query`. This file
//! owns the buffer and the `record`/`now_ms`/`truncate_payload` helpers.

mod query;
mod types;

pub use query::{provider_stats, query, TcpLogPage, TcpProviderStats};
pub use types::{ErrorClass, ResponseType, TcpLogEntry};

use std::collections::VecDeque;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_ENTRIES: usize = 500;

/// Truncated request/response payload for log inspection.
const MAX_PAYLOAD_BYTES: usize = 2048;

pub(super) static LOG: std::sync::LazyLock<RwLock<VecDeque<TcpLogEntry>>> =
    std::sync::LazyLock::new(|| RwLock::new(VecDeque::with_capacity(MAX_ENTRIES)));

pub fn record(entry: TcpLogEntry) {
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

pub fn truncate_payload(data: &[u8]) -> String {
    let s = String::from_utf8_lossy(&data[..data.len().min(MAX_PAYLOAD_BYTES)]);
    if data.len() > MAX_PAYLOAD_BYTES {
        format!("{}...[truncated, {} total]", s, data.len())
    } else {
        s.to_string()
    }
}
