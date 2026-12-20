//! MOR RPC Protocol types — struct/enum definitions.

use serde::{Deserialize, Serialize};

/// RPC Message wrapper that serializes with raw params
pub struct RpcMessage {
    pub id: String,
    pub method: String,
    /// Pre-serialized JSON params
    pub params_json: String,
}

impl RpcMessage {
    /// Serialize to JSON string, embedding params as raw JSON
    pub fn to_json(&self) -> String {
        format!(
            r#"{{"id":"{}","method":"{}","params":{}}}"#,
            self.id, self.method, self.params_json
        )
    }
}

/// RPC Response (from provider)
// 2026-04-28: id is Option because some providers omit it in encrypted responses.
// The decrypted JSON from ECIES may not include the JSON-RPC id field.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcResponse {
    #[serde(default)]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

/// RPC Error
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// Session request params for signing (without signature field)
/// Field order MUST match Go: user, key, spend, timestamp, bidid
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionReqUnsigned {
    pub user: String,
    pub key: String,
    pub spend: String,
    pub timestamp: u64,
    pub bidid: String,
}

/// Session request params (with signature)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionReq {
    pub signature: String,
    pub user: String,
    pub key: String,
    pub spend: String,
    pub timestamp: u64,
    pub bidid: String,
}

/// Session prompt request params for signing (without signature field)
/// NOTE: Field order MUST match Go struct for signature verification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionPromptReqUnsigned {
    pub sessionid: String,
    pub message: String,
    pub timestamp: u64,
}

/// Session prompt request params (with signature)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionPromptReq {
    pub signature: String,
    pub sessionid: String,
    pub message: String,
    pub timestamp: u64,
}

/// Session report request params for signing (without signature)
/// Field order MUST match Go struct: message, timestamp (Go serializes in struct field order)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionReportReqUnsigned {
    pub message: String,
    pub timestamp: u64,
}

/// Session report request params (with signature)
/// Go struct order: Signature (omitempty), Message, Timestamp
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionReportReq {
    pub signature: String,
    pub message: String,
    pub timestamp: u64,
}

/// Session report response from provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionReportRes {
    /// ABI-encoded receipt (hex string)
    pub message: String,
    /// Provider's ECDSA signature over keccak256(message) (hex string)
    #[serde(rename = "signedReport")]
    pub signed_report: String,
}

/// Session prompt response
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPromptRes {
    pub message: String,
    pub timestamp: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// Session initiation response from provider
/// Contains the approval data needed to open session on-chain
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInitRes {
    /// Hex signature of this response
    #[serde(rename = "signature", default)]
    pub signature: String,
    /// Provider's public key (hex) - may be in "pubKey" or "message" field depending on provider
    #[serde(rename = "pubKey", alias = "message", default)]
    pub pub_key: String,
    /// User address
    #[serde(rename = "user", default)]
    pub user: String,
    /// ABI-encoded approval: (bidId, chainId, userAddress, timestamp)
    #[serde(rename = "approval", default)]
    pub approval: String,
    /// Signature of the approval data
    #[serde(rename = "approvalSig", default)]
    pub approval_sig: String,
    /// Timestamp
    #[serde(rename = "timestamp", default)]
    pub timestamp: u64,
}
