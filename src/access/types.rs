//! Core access-control types: roles, identity, and configuration.

use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// User role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Inference,
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Role::Admin => write!(f, "admin"),
            Role::Inference => write!(f, "inference"),
        }
    }
}

/// Authenticated identity.
#[derive(Debug, Clone, Serialize)]
pub struct Identity {
    /// Display name (email or API key name)
    pub name: String,
    /// Role
    pub role: Role,
    /// Auth source
    pub source: AuthSource,
    /// Key ID (for usage tracking, None if not API key auth)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    /// Allowed models (JSON array, None = all models)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_models: Option<Vec<String>>,
    /// Max tokens per request (None = no limit)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens_per_request: Option<i64>,
    /// Max concurrent lane claims for this key (None = no per-key limit)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane_quota: Option<i64>,
}

/// How the user authenticated.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthSource {
    /// Cloudflare Access header
    CloudflareAccess,
    /// API key in Authorization header
    ApiKey,
}

/// API key configuration.
#[derive(Debug, Clone)]
pub struct ApiKeyConfig {
    pub role: Role,
    pub name: String,
}

/// Access control configuration.
#[derive(Debug, Clone, Default)]
pub struct AccessConfig {
    /// Admin email addresses (from Cloudflare Access)
    pub admin_emails: Vec<String>,
    /// API keys: key -> config
    pub api_keys: HashMap<String, ApiKeyConfig>,
    /// Whether auth is required (false by default — only `pistachio gateway` sets true)
    pub require_auth: bool,
}

// Default is derived above via #[derive(Default)] on AccessConfig.

impl AccessConfig {
    /// Create config from environment variables.
    ///
    /// ENV vars:
    /// - `GATEWAY_ADMIN_EMAILS`: comma-separated admin emails
    /// - `GATEWAY_API_KEY`: single API key (admin role, for simple setups)
    /// - `GATEWAY_API_KEYS`: JSON map of keys, e.g. `{"sk_abc":{"role":"admin","name":"Rob"}}`
    /// - `GATEWAY_REQUIRE_AUTH`: "true" to require auth (default: false)
    pub fn from_env() -> Self {
        let admin_emails: Vec<String> = std::env::var("GATEWAY_ADMIN_EMAILS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let mut api_keys = HashMap::new();

        // Simple single-key mode
        if let Ok(key) = std::env::var("GATEWAY_API_KEY") {
            if !key.is_empty() {
                api_keys.insert(
                    key,
                    ApiKeyConfig {
                        role: Role::Admin,
                        name: "default".to_string(),
                    },
                );
            }
        }

        // Advanced multi-key mode (JSON)
        if let Ok(keys_json) = std::env::var("GATEWAY_API_KEYS") {
            if let Ok(parsed) =
                serde_json::from_str::<HashMap<String, serde_json::Value>>(&keys_json)
            {
                for (key, val) in parsed {
                    let role = match val.get("role").and_then(|r| r.as_str()) {
                        Some("admin") => Role::Admin,
                        _ => Role::Inference,
                    };
                    let name = val
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("unnamed")
                        .to_string();
                    api_keys.insert(key, ApiKeyConfig { role, name });
                }
            }
        }

        // Auth off by default (pistachio serve = local, wallet+NFT only).
        // pistachio gateway sets GATEWAY_REQUIRE_AUTH=true automatically.
        let require_auth = std::env::var("GATEWAY_REQUIRE_AUTH")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(false);

        Self {
            admin_emails,
            api_keys,
            require_auth,
        }
    }

    /// Resolve identity from request headers (env-var keys + Cloudflare Access).
    pub fn resolve(&self, headers: &HeaderMap) -> Option<Identity> {
        // 1. Check Cloudflare Access header
        if let Some(email) = headers
            .get("cf-access-authenticated-user-email")
            .and_then(|v| v.to_str().ok())
        {
            let email_lower = email.to_lowercase();
            let role = if self.admin_emails.contains(&email_lower) {
                Role::Admin
            } else {
                Role::Inference
            };
            return Some(Identity {
                name: email_lower,
                role,
                source: AuthSource::CloudflareAccess,
                key_id: None,
                allowed_models: None,
                max_tokens_per_request: None,
                lane_quota: None,
            });
        }

        // 2. Check Authorization: Bearer <key> or x-api-key header (Anthropic SDK uses x-api-key)
        let key_from_header = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .map(|auth| {
                auth.strip_prefix("Bearer ")
                    .or_else(|| auth.strip_prefix("bearer "))
                    .unwrap_or(auth)
                    .to_string()
            })
            .or_else(|| {
                headers
                    .get("x-api-key")
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.to_string())
            });

        if let Some(key) = key_from_header {
            if let Some(config) = self.api_keys.get(key.as_str()) {
                return Some(Identity {
                    name: config.name.clone(),
                    role: config.role,
                    source: AuthSource::ApiKey,
                    key_id: None,
                    allowed_models: None,
                    max_tokens_per_request: None,
                    lane_quota: None,
                });
            }
        }

        // 3. No auth — if not required, return anonymous admin (backwards compat)
        if !self.require_auth {
            return Some(Identity {
                name: "anonymous".to_string(),
                role: Role::Admin,
                source: AuthSource::ApiKey,
                key_id: None,
                allowed_models: None,
                max_tokens_per_request: None,
                lane_quota: None,
            });
        }

        None
    }

    /// Extract Bearer token from headers.
    pub fn extract_bearer(headers: &HeaderMap) -> Option<String> {
        headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .map(|auth| {
                auth.strip_prefix("Bearer ")
                    .or_else(|| auth.strip_prefix("bearer "))
                    .unwrap_or(auth)
                    .to_string()
            })
    }
}
