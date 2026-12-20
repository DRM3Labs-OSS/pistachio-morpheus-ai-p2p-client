//! TCP log entry types and error classification.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct TcpLogEntry {
    pub ts: u64,
    pub method: String,
    pub endpoint: String,
    pub session_id: Option<String>,
    pub bid_id: Option<String>,
    pub model_id: Option<String>,

    // Phase timing (milliseconds)
    pub connect_ms: u64,
    pub write_ms: u64,
    pub read_ms: u64,
    pub total_ms: u64,

    // Bytes
    pub request_bytes: usize,
    pub response_bytes: usize,

    // Truncated payloads for debugging
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_head: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_head: Option<String>,

    // Outcome
    pub ok: bool,
    pub response_type: ResponseType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_class: Option<ErrorClass>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ResponseType {
    Approval,
    PlainJson,
    EciesEncrypted,
    ProviderReport,
    Error,
    Timeout,
    ConnectFailed,
    Empty,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorClass {
    NoCapacity,
    SessionNotFound,
    BidNotFound,
    InvalidSignature,
    BackendError,
    RateLimit,
    PayloadTooLarge,
    TeeVerification,
    ConnectTimeout,
    ReadTimeout,
    ConnectRefused,
    EmptyResponse,
    ParseError,
    Unknown,
}

impl ErrorClass {
    pub fn classify(error_msg: &str) -> Self {
        let lower = error_msg.to_lowercase();
        if lower.contains("no capacity") {
            Self::NoCapacity
        } else if lower.contains("failed to get session") {
            Self::SessionNotFound
        } else if lower.contains("failed to get bid") {
            Self::BidNotFound
        } else if lower.contains("invalid signature") {
            Self::InvalidSignature
        } else if lower.contains("failed to prompt") || lower.contains("backend") {
            Self::BackendError
        } else if lower.contains("rate_limit") || lower.contains("429") {
            Self::RateLimit
        } else if lower.contains("too large") || lower.contains("payload") {
            Self::PayloadTooLarge
        } else if lower.contains("tee verification") {
            Self::TeeVerification
        } else if lower.contains("connect timeout") || lower.contains("not responding") {
            Self::ConnectTimeout
        } else if lower.contains("did not respond within")
            || lower.contains("timeout after")
            || lower.contains("read timeout")
        {
            Self::ReadTimeout
        } else if lower.contains("connect failed") || lower.contains("connection refused") {
            Self::ConnectRefused
        } else if lower.contains("empty response") {
            Self::EmptyResponse
        } else if lower.contains("parse") {
            Self::ParseError
        } else {
            Self::Unknown
        }
    }
}
