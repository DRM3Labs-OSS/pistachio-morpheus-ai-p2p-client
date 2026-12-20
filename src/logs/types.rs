//! Log entry value types: level, category, and the structured entry.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Log severity level.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Debug,
}

/// Log category for filtering and UI grouping.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogCategory {
    System,
    Session,
    Inference,
    Provider,
    Protocol,
    Contract,
    Wallet,
    Catalog,
    Plan,
}

/// A structured log entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: DateTime<Utc>,
    pub level: LogLevel,
    pub category: LogCategory,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    /// Trace ID for correlating related log entries (e.g., all logs from one inference request)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
}

impl LogEntry {
    /// Create a new log entry.
    pub fn new(level: LogLevel, category: LogCategory, message: impl Into<String>) -> Self {
        Self {
            timestamp: Utc::now(),
            level,
            category,
            message: message.into(),
            data: None,
            trace_id: None,
        }
    }

    /// Attach structured data to the log entry.
    pub fn with_data(mut self, data: serde_json::Value) -> Self {
        self.data = Some(data);
        self
    }

    /// Attach a trace ID for request correlation.
    pub fn with_trace_id(mut self, trace_id: Option<impl Into<String>>) -> Self {
        self.trace_id = trace_id.map(|t| t.into());
        self
    }

    /// Attach duration in milliseconds to the log entry data.
    pub fn with_duration(mut self, duration_ms: u64) -> Self {
        let data = self.data.take().unwrap_or(serde_json::json!({}));
        if let serde_json::Value::Object(mut map) = data {
            map.insert(
                "duration_ms".to_string(),
                serde_json::Value::Number(duration_ms.into()),
            );
            self.data = Some(serde_json::Value::Object(map));
        } else {
            self.data = Some(serde_json::json!({ "duration_ms": duration_ms }));
        }
        self
    }
}
