//! JSON-RPC wire shapes and response parsing for the pool.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize)]
pub(super) struct JsonRpcRequest<'a> {
    pub jsonrpc: &'static str,
    pub id: u64,
    pub method: &'a str,
    pub params: Value,
}

#[derive(Debug, Deserialize)]
struct JsonRpcResponse {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    #[allow(dead_code)]
    id: Option<Value>,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<JsonRpcErrorBody>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcErrorBody {
    code: i64,
    message: String,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ResponseError {
    #[error("invalid json: {0}")]
    InvalidJson(String),
    #[error("rpc error {code} {message}")]
    RpcError { code: i64, message: String },
    #[error("no result in response")]
    EmptyResult,
}

pub(super) fn parse_rpc_response(bytes: &[u8]) -> Result<Value, ResponseError> {
    let parsed: JsonRpcResponse =
        serde_json::from_slice(bytes).map_err(|e| ResponseError::InvalidJson(e.to_string()))?;
    if let Some(err) = parsed.error {
        return Err(ResponseError::RpcError {
            code: err.code,
            message: err.message,
        });
    }
    parsed.result.ok_or(ResponseError::EmptyResult)
}
