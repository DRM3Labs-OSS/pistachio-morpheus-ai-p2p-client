//! Structured logging with WebSocket broadcast support.
//!
//! Provides categorized log entries that can be streamed to the UI
//! via WebSocket and queried via REST.
//!
//! Value types live in `types`, the global broadcaster + `log*` helpers in
//! `broadcast`, and the `tracing` bridge layer in `bridge`.

mod bridge;
mod broadcast;
mod types;

pub use broadcast::{
    broadcaster, error, error_with_data, error_with_trace, info_with_data,
    info_with_data_and_trace, info_with_trace, init_bridge_runtime, log, log_with_trace,
    warn_with_trace, LogBroadcaster,
};
pub use types::{LogCategory, LogEntry, LogLevel};

#[cfg(feature = "serve")]
pub use bridge::WebSocketBridgeLayer;
