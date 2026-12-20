//! OpenAI-compatible error responses and SDK error mapping.

use axum::{http::StatusCode, Json};
use serde::Serialize;

/// OpenAI-compatible error response body.
#[derive(Serialize)]
struct _OpenAiError {
    error: _OpenAiErrorDetail,
}

#[derive(Serialize)]
struct _OpenAiErrorDetail {
    message: String,
    #[serde(rename = "type")]
    error_type: String,
    param: Option<String>,
    code: Option<String>,
}

/// Convert SDK error to OpenAI-compatible HTTP response.
pub fn sdk_error_to_status(e: &crate::error::Error) -> StatusCode {
    sdk_error_status_and_type(e).0
}

fn sdk_error_status_and_type(e: &crate::error::Error) -> (StatusCode, &'static str) {
    match e.code.as_str() {
        "no_open_lane" | "all_lanes_busy" | "session_busy" => {
            (StatusCode::TOO_MANY_REQUESTS, "rate_limit_error")
        }
        "model_not_found" | "no_session" | "no_providers" | "sessions_expired" => {
            (StatusCode::NOT_FOUND, "invalid_request_error")
        }
        "sessions_not_synced" | "all_providers_failed" => {
            (StatusCode::SERVICE_UNAVAILABLE, "server_error")
        }
        "provider_timeout" => (StatusCode::GATEWAY_TIMEOUT, "server_error"),
        "provider_http_error" | "provider_unreachable" | "no_provider" => {
            (StatusCode::BAD_GATEWAY, "server_error")
        }
        "insufficient_balance" | "config_error" => {
            (StatusCode::BAD_REQUEST, "invalid_request_error")
        }
        "parse_error" | "json_error" => (StatusCode::BAD_REQUEST, "invalid_request_error"),
        "payload_too_large" => (StatusCode::PAYLOAD_TOO_LARGE, "invalid_request_error"),
        "session_expired" => (StatusCode::CONFLICT, "invalid_request_error"),
        _ => {
            let status = e
                .status
                .map(|s| StatusCode::from_u16(s).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR))
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (status, "server_error")
        }
    }
}

pub fn sdk_error_to_response(e: &crate::error::Error) -> (StatusCode, Json<serde_json::Value>) {
    let (status, error_type) = sdk_error_status_and_type(e);

    let param = e.model.as_ref().map(|_| "model".to_string());

    (
        status,
        Json(serde_json::json!({
            "error": {
                "message": e.message,
                "type": error_type,
                "param": param,
                "code": e.code,
            }
        })),
    )
}

/// Auth error in OpenAI format.
pub(super) fn openai_auth_error(message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({
            "error": {
                "message": message,
                "type": "authentication_error",
                "param": null,
                "code": "unauthorized",
            }
        })),
    )
}

/// Permission error in OpenAI format.
pub(super) fn openai_permission_error(message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "error": {
                "message": message,
                "type": "permission_error",
                "param": null,
                "code": "forbidden",
            }
        })),
    )
}

/// OpenAI-compatible bad request error.
pub fn openai_bad_request(
    message: &str,
    param: Option<&str>,
) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({
            "error": {
                "message": message,
                "type": "invalid_request_error",
                "param": param,
                "code": "bad_request",
            }
        })),
    )
}

/// OpenAI-compatible internal error.
pub fn openai_internal_error(message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "error": {
                "message": message,
                "type": "server_error",
                "param": null,
                "code": "internal_error",
            }
        })),
    )
}
