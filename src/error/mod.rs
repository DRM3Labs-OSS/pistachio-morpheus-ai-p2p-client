//! Error types with clear attribution.
//!
//! Every error clearly identifies whose fault it is:
//! - `[pistachio]` - Our fault (config, lane management, etc.)
//! - `[provider]` - Provider's fault (timeout, error response, etc.)

mod conversions;
mod kinds;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Result type alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Error source - whose fault is it?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorSource {
    /// Our fault - SDK misconfiguration, lane exhaustion, etc.
    #[serde(alias = "morpheus_sdk")]
    PistachioSdk,
    /// Provider's fault - timeout, error response, unreachable, etc.
    Provider,
}

impl fmt::Display for ErrorSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PistachioSdk => write!(f, "pistachio"),
            Self::Provider => write!(f, "provider"),
        }
    }
}

/// Main error type.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Error {
    /// Error code (e.g., "no_open_lane", "provider_timeout")
    pub code: String,
    /// Human-readable message with [source] prefix
    pub message: String,
    /// Where the error originated
    pub source: ErrorSource,
    /// Provider ID if applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Model ID if applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// HTTP status if applicable
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// Retry after milliseconds (for rate limits, lane exhaustion)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
    /// Additional context
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
}

impl Error {
    /// Create SDK error (our fault).
    pub fn sdk(code: impl Into<String>, message: impl Into<String>) -> Self {
        let code = code.into();
        let message = message.into();
        Self {
            code,
            message: format!("[pistachio] {}", message),
            source: ErrorSource::PistachioSdk,
            provider: None,
            model: None,
            status: None,
            retry_after_ms: None,
            context: None,
        }
    }

    /// Create provider error (their fault).
    pub fn provider(
        code: impl Into<String>,
        message: impl Into<String>,
        provider_id: impl Into<String>,
    ) -> Self {
        let code = code.into();
        let message = message.into();
        let provider_id = provider_id.into();
        Self {
            code,
            message: format!("[provider/{}] {}", provider_id, message),
            source: ErrorSource::Provider,
            provider: Some(provider_id),
            model: None,
            status: None,
            retry_after_ms: None,
            context: None,
        }
    }

    /// Add model context.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Add HTTP status.
    pub fn with_status(mut self, status: u16) -> Self {
        self.status = Some(status);
        self
    }

    /// Add retry-after.
    pub fn with_retry_after(mut self, ms: u64) -> Self {
        self.retry_after_ms = Some(ms);
        self
    }

    /// Add context.
    pub fn with_context(mut self, context: serde_json::Value) -> Self {
        self.context = Some(context);
        self
    }

}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Error {}
