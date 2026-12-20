//! Tracing layer that bridges `tracing` events to the WebSocket broadcaster.
//!
//! Events emitted by `logs::log()` / `logs::log_with_trace()` are marked with
//! `from_log_system = true` and skipped here to avoid duplicate broadcast.
//! All other tracing events (from `tracing::info!()` etc.) are bridged through
//! with category extracted from the `category` field if present.

use super::broadcast::{broadcaster, BRIDGE_RUNTIME};
use super::types::{LogCategory, LogEntry, LogLevel};

#[cfg(feature = "serve")]
pub struct WebSocketBridgeLayer;

#[cfg(feature = "serve")]
impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for WebSocketBridgeLayer {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let mut visitor = MessageVisitor::default();
        event.record(&mut visitor);

        // Skip events already published by logs::log() / logs::log_with_trace()
        if visitor.from_log_system {
            return;
        }

        if let Some(message) = visitor.message {
            let level = match *event.metadata().level() {
                tracing::Level::ERROR => LogLevel::Error,
                tracing::Level::WARN => LogLevel::Warn,
                tracing::Level::DEBUG => LogLevel::Debug,
                _ => LogLevel::Info,
            };

            // Preserve category from tracing field if present
            let category = visitor
                .category
                .as_deref()
                .and_then(|c| match c {
                    "Session" | "session" => Some(LogCategory::Session),
                    "Inference" | "inference" => Some(LogCategory::Inference),
                    "Provider" | "provider" => Some(LogCategory::Provider),
                    "Protocol" | "protocol" => Some(LogCategory::Protocol),
                    "Contract" | "contract" => Some(LogCategory::Contract),
                    "Wallet" | "wallet" => Some(LogCategory::Wallet),
                    "Catalog" | "catalog" => Some(LogCategory::Catalog),
                    "Plan" | "plan" => Some(LogCategory::Plan),
                    _ => None,
                })
                .unwrap_or(LogCategory::System);

            let entry = LogEntry::new(level, category, message);

            // Bridge sync tracing to async broadcaster
            if let Some(handle) = BRIDGE_RUNTIME.get() {
                drop(handle.spawn(async move {
                    broadcaster().publish(entry).await;
                }));
            }
        }
    }
}

/// Visitor to extract message, category, and from_log_system fields from a tracing event.
#[derive(Default)]
struct MessageVisitor {
    message: Option<String>,
    category: Option<String>,
    from_log_system: bool,
}

impl tracing::field::Visit for MessageVisitor {
    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        if field.name() == "from_log_system" {
            self.from_log_system = value;
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "message" => self.message = Some(value.to_string()),
            "category" => self.category = Some(value.to_string()),
            _ => {}
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        match field.name() {
            "message" => self.message = Some(format!("{:?}", value)),
            "category" => self.category = Some(format!("{:?}", value)),
            _ => {}
        }
    }
}
