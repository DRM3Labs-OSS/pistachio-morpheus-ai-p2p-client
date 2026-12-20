//! Conversions from common error types into [`Error`].

use super::Error;

// Conversion from common error types
impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            Self::sdk("request_timeout", format!("HTTP request timeout: {}", e))
        } else if e.is_connect() {
            Self::sdk("connection_error", format!("Connection failed: {}", e))
        } else {
            Self::sdk("http_error", format!("HTTP error: {}", e))
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::sdk("json_error", format!("JSON error: {}", e))
    }
}

impl From<std::env::VarError> for Error {
    fn from(e: std::env::VarError) -> Self {
        Self::config(format!("Environment variable error: {}", e))
    }
}
