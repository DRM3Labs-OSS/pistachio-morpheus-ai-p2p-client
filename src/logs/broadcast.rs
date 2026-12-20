//! Global broadcaster, the bridge runtime handle, and the `log*` helpers.

use std::sync::{Arc, OnceLock};
use tokio::sync::{broadcast, RwLock};

use super::types::{LogCategory, LogEntry, LogLevel};

/// Maximum number of recent log entries to retain.
const MAX_RECENT_LOGS: usize = 500;

/// Broadcast channel capacity.
const BROADCAST_CAPACITY: usize = 256;

/// Broadcasts log entries to WebSocket subscribers and retains recent history.
pub struct LogBroadcaster {
    sender: broadcast::Sender<LogEntry>,
    recent: Arc<RwLock<Vec<LogEntry>>>,
}

impl LogBroadcaster {
    fn new() -> Self {
        let (sender, _) = broadcast::channel(BROADCAST_CAPACITY);
        Self {
            sender,
            recent: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Subscribe to live log entries.
    pub fn subscribe(&self) -> broadcast::Receiver<LogEntry> {
        self.sender.subscribe()
    }

    /// Get recent log entries.
    pub async fn recent_logs(&self) -> Vec<LogEntry> {
        self.recent.read().await.clone()
    }

    /// Publish a log entry.
    pub async fn publish(&self, entry: LogEntry) {
        // Store in recent buffer
        {
            let mut recent = self.recent.write().await;
            recent.push(entry.clone());
            if recent.len() > MAX_RECENT_LOGS {
                let drain_to = recent.len() - MAX_RECENT_LOGS;
                recent.drain(..drain_to);
            }
        }

        // Broadcast to WebSocket subscribers; log if channel is full (subscribers lagging)
        if let Err(e) = self.sender.send(entry) {
            tracing::trace!("Log broadcast dropped (no active subscribers): {}", e);
        }
    }
}

/// Global broadcaster singleton.
static BROADCASTER: OnceLock<LogBroadcaster> = OnceLock::new();

/// Get the global log broadcaster.
pub fn broadcaster() -> &'static LogBroadcaster {
    BROADCASTER.get_or_init(LogBroadcaster::new)
}

/// Tokio runtime handle for bridging sync tracing to async log broadcast.
pub(super) static BRIDGE_RUNTIME: OnceLock<tokio::runtime::Handle> = OnceLock::new();

/// Initialize the bridge runtime handle (call from async context at startup).
///
/// Safe to call from outside an async context — falls back to creating a
/// minimal runtime if `Handle::current()` is unavailable.
pub fn init_bridge_runtime() {
    let _ = BRIDGE_RUNTIME.get_or_init(|| {
        tokio::runtime::Handle::try_current().unwrap_or_else(|_| {
            // Not inside a tokio runtime yet — create a minimal one for the bridge
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("failed to create bridge runtime");
            // Leak to keep it alive for the process lifetime
            let rt = Box::leak(Box::new(rt));
            rt.handle().clone()
        })
    });
}

/// Log a structured entry.
pub async fn log(entry: LogEntry) {
    // Also emit via tracing (marked so bridge layer skips it to avoid duplicates)
    match entry.level {
        LogLevel::Error => {
            tracing::error!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
        LogLevel::Warn => {
            tracing::warn!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
        LogLevel::Debug => {
            tracing::debug!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
        LogLevel::Info => {
            tracing::info!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
    }

    broadcaster().publish(entry).await;
}

/// Log an info entry with structured data.
pub async fn info_with_data(
    category: LogCategory,
    message: impl Into<String>,
    data: serde_json::Value,
) {
    let entry = LogEntry::new(LogLevel::Info, category, message).with_data(data);
    log(entry).await;
}

/// Log an error entry.
pub async fn error(category: LogCategory, message: impl Into<String>) {
    let entry = LogEntry::new(LogLevel::Error, category, message);
    log(entry).await;
}

/// Log an error entry with structured data.
pub async fn error_with_data(
    category: LogCategory,
    message: impl Into<String>,
    data: serde_json::Value,
) {
    let entry = LogEntry::new(LogLevel::Error, category, message).with_data(data);
    log(entry).await;
}

/// Log an info entry with a trace ID for request correlation.
pub async fn info_with_trace(
    category: LogCategory,
    message: impl Into<String>,
    trace_id: Option<String>,
) {
    let entry = LogEntry::new(LogLevel::Info, category, message).with_trace_id(trace_id);
    log(entry).await;
}

/// Log an info entry with structured data and a trace ID.
pub async fn info_with_data_and_trace(
    category: LogCategory,
    message: impl Into<String>,
    data: serde_json::Value,
    trace_id: Option<String>,
) {
    let entry = LogEntry::new(LogLevel::Info, category, message)
        .with_data(data)
        .with_trace_id(trace_id);
    log(entry).await;
}

/// Log an error entry with a trace ID.
pub async fn error_with_trace(
    category: LogCategory,
    message: impl Into<String>,
    trace_id: Option<String>,
) {
    let entry = LogEntry::new(LogLevel::Error, category, message).with_trace_id(trace_id);
    log(entry).await;
}

/// Log a warn entry with a trace ID.
pub async fn warn_with_trace(
    category: LogCategory,
    message: impl Into<String>,
    trace_id: Option<String>,
) {
    let entry = LogEntry::new(LogLevel::Warn, category, message).with_trace_id(trace_id);
    log(entry).await;
}

/// Log a full entry with a trace ID.
pub async fn log_with_trace(mut entry: LogEntry, trace_id: Option<String>) {
    entry.trace_id = trace_id;
    // Also emit via tracing (marked so bridge layer skips it to avoid duplicates)
    match entry.level {
        LogLevel::Error => {
            tracing::error!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
        LogLevel::Warn => {
            tracing::warn!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
        LogLevel::Debug => {
            tracing::debug!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
        LogLevel::Info => {
            tracing::info!(from_log_system = true, category = ?entry.category, "{}", entry.message)
        }
    }
    broadcaster().publish(entry).await;
}
