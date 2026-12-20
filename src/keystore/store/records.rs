//! Serializable record types for the gateway key store.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyRecord {
    pub id: String,
    pub key: String,
    pub name: String,
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    pub notes: Option<String>,
    pub role: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_rpm: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_rpd: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_models: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens_per_request: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane_quota: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyUsageStats {
    pub total_requests: i64,
    pub total_tokens: i64,
    pub requests_today: i64,
    pub tokens_today: i64,
    pub requests_this_minute: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageEntry {
    pub id: i64,
    pub key_id: String,
    pub timestamp: String,
    pub model: Option<String>,
    pub tokens: Option<i64>,
    pub latency_ms: Option<i64>,
    pub status: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupRecord {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub key_count: i64,
}
