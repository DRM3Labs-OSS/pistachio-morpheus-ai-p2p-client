//! Configuration for `pistachio provider` (Morpheus MOR-RPC -> OpenAI API proxy node).

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Default Base mainnet chain ID.
pub const DEFAULT_CHAIN_ID: u64 = 8453;
/// Default MOR-RPC TCP listen address.
pub const DEFAULT_LISTEN_ADDR: &str = "0.0.0.0:3333";
/// Default maximum concurrent inference prompts.
pub const DEFAULT_MAX_CONCURRENT: usize = 16;
/// Default upstream HTTP timeout in seconds.
pub const DEFAULT_UPSTREAM_TIMEOUT_SECS: u64 = 180;
/// Default signature timestamp skew tolerance in seconds.
pub const DEFAULT_TIMESTAMP_SKEW_SECS: u64 = 300;

/// Full configuration for running a Morpheus Provider node backed by any
/// OpenAI-compatible upstream HTTP API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderNodeConfig {
    /// TCP bind address for the MOR-RPC server (e.g. `0.0.0.0:3333`).
    #[serde(default = "default_listen")]
    pub listen: String,

    /// Optional HTTP health/status bind address (e.g. `127.0.0.1:3334`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_listen: Option<String>,

    /// Public `host:port` registered on Base Diamond `ProviderRegistry`
    /// (e.g. `node.example.com:3333`).
    #[serde(default)]
    pub public_endpoint: String,

    /// Provider wallet private key (hex). Supports `${ENV_VAR}` expansion so
    /// secrets stay out of TOML files. Falls back to `PROVIDER_PRIVATE_KEY` or
    /// `PRIVATE_KEY` env vars when omitted.
    #[serde(default, skip_serializing)]
    pub private_key: Option<String>,

    /// EVM chain ID (8453 = Base mainnet).
    #[serde(default = "default_chain_id")]
    pub chain_id: u64,

    /// Maximum simultaneous `session.prompt` streams before returning
    /// JSON-RPC `-32000 "no capacity"`.
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent: usize,

    /// Verify on-chain session ownership/expiry via Base Diamond (`true` in
    /// production; `false` only for offline local testing with zero MOR/ETH).
    #[serde(default = "default_true")]
    pub verify_on_chain: bool,

    /// Maximum allowed clock skew (seconds) on signed MOR-RPC requests.
    #[serde(default = "default_timestamp_skew")]
    pub timestamp_skew_secs: u64,

    /// Optional Base RPC URL override (defaults to Pistachio's zero-cost free
    /// multi-RPC pool).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpc_url: Option<String>,

    /// OpenAI-compatible upstream API configuration.
    pub upstream: UpstreamConfig,

    /// Model routes mapping Morpheus bids / model names to upstream model IDs.
    #[serde(default)]
    pub models: Vec<ProviderModelRoute>,
}

/// Upstream OpenAI-compatible HTTP endpoint (OpenAI, OpenRouter, Together,
/// Fireworks, Groq, DeepInfra, vLLM, Ollama, LM Studio, or another Pistachio).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamConfig {
    /// Base URL ending with `/v1` (e.g. `https://api.openai.com/v1`,
    /// `https://openrouter.ai/api/v1`, `http://127.0.0.1:11434/v1`).
    pub base_url: String,

    /// Bearer API key. Supports `${ENV_VAR}` expansion; optional for local
    /// servers like Ollama or vLLM.
    #[serde(default, skip_serializing)]
    pub api_key: Option<String>,

    /// Optional extra HTTP headers sent on every upstream request
    /// (e.g. `HTTP-Referer` / `X-Title` for OpenRouter).
    #[serde(default)]
    pub extra_headers: HashMap<String, String>,

    /// Request timeout in seconds (default: 180).
    #[serde(default = "default_upstream_timeout")]
    pub timeout_secs: u64,
}

/// Mapping from an on-chain Morpheus bid / model name to an upstream OpenAI
/// model identifier.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderModelRoute {
    /// On-chain 32-byte bid ID (`0x...`). Leave empty only for local dev mode.
    #[serde(default)]
    pub bid_id: String,

    /// Morpheus model name advertised on-chain (e.g. `llama-3.3-70b`).
    pub morpheus_model: String,

    /// Upstream model ID sent to `{upstream.base_url}/chat/completions`
    /// (e.g. `meta-llama/llama-3.3-70b-instruct` or `gpt-4o-mini`).
    pub upstream_model: String,

    /// Optional human reference price in MOR/day (used by `provider post-bid`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_mor_per_day: Option<f64>,
}

fn default_listen() -> String {
    DEFAULT_LISTEN_ADDR.to_string()
}

fn default_chain_id() -> u64 {
    DEFAULT_CHAIN_ID
}

fn default_max_concurrent() -> usize {
    DEFAULT_MAX_CONCURRENT
}

fn default_true() -> bool {
    true
}

fn default_upstream_timeout() -> u64 {
    DEFAULT_UPSTREAM_TIMEOUT_SECS
}

fn default_timestamp_skew() -> u64 {
    DEFAULT_TIMESTAMP_SKEW_SECS
}

/// Expand `${ENV_VAR}` placeholders in config strings so secrets stay in env.
pub fn expand_env_vars(input: &str) -> Result<String> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            return Err(Error::config(format!(
                "Unterminated ${{...}} placeholder in provider config: {}",
                input
            )));
        };
        let var = &after[..end];
        let val = std::env::var(var).map_err(|_| {
            Error::config(format!(
                "Environment variable {} referenced in provider config is not set",
                var
            ))
        })?;
        out.push_str(&val);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

impl ProviderNodeConfig {
    /// Load and validate a provider TOML config file with `${ENV_VAR}` expansion.
    pub fn from_toml_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let raw = std::fs::read_to_string(path).map_err(|e| {
            Error::config(format!(
                "Failed to read provider config {}: {}",
                path.display(),
                e
            ))
        })?;
        Self::from_toml_str(&raw)
    }

    /// Parse and validate a TOML config string.
    pub fn from_toml_str(raw: &str) -> Result<Self> {
        let mut cfg: Self = toml::from_str(raw)
            .map_err(|e| Error::config(format!("Invalid provider TOML config: {}", e)))?;
        cfg.resolve_env()?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Resolve `${ENV_VAR}` references and env fallbacks.
    pub fn resolve_env(&mut self) -> Result<()> {
        self.upstream.base_url = expand_env_vars(&self.upstream.base_url)?;
        if let Some(ref key) = self.upstream.api_key {
            let expanded = expand_env_vars(key)?;
            self.upstream.api_key = if expanded.trim().is_empty() {
                None
            } else {
                Some(expanded)
            };
        } else if let Ok(env_key) =
            std::env::var("UPSTREAM_API_KEY").or_else(|_| std::env::var("OPENAI_API_KEY"))
        {
            if !env_key.trim().is_empty() {
                self.upstream.api_key = Some(env_key);
            }
        }

        if let Some(ref pk) = self.private_key {
            self.private_key = Some(expand_env_vars(pk)?);
        } else if let Ok(env_pk) =
            std::env::var("PROVIDER_PRIVATE_KEY").or_else(|_| std::env::var("PRIVATE_KEY"))
        {
            if !env_pk.trim().is_empty() {
                self.private_key = Some(env_pk);
            }
        }

        let mut expanded_headers = HashMap::with_capacity(self.upstream.extra_headers.len());
        for (k, v) in &self.upstream.extra_headers {
            expanded_headers.insert(k.clone(), expand_env_vars(v)?);
        }
        self.upstream.extra_headers = expanded_headers;
        Ok(())
    }

    /// Validate required fields and route invariants.
    pub fn validate(&self) -> Result<()> {
        if self.listen.trim().is_empty() {
            return Err(Error::config("provider config: `listen` cannot be empty"));
        }
        if self.upstream.base_url.trim().is_empty() {
            return Err(Error::config(
                "provider config: `upstream.base_url` cannot be empty",
            ));
        }
        if self.max_concurrent == 0 {
            return Err(Error::config(
                "provider config: `max_concurrent` must be >= 1",
            ));
        }
        if self.models.is_empty() {
            return Err(Error::config(
                "provider config: configure at least one `[[models]]` route",
            ));
        }
        for route in &self.models {
            if route.upstream_model.trim().is_empty() {
                return Err(Error::config(
                    "provider config: every `[[models]]` entry needs `upstream_model`",
                ));
            }
        }
        Ok(())
    }

    /// Find the route for an incoming `bid_id`, falling back to matching model
    /// name or the first route (only when `bid_id` is empty/wildcard in dev).
    pub fn resolve_route(
        &self,
        bid_id: Option<&str>,
        requested_model: Option<&str>,
    ) -> Option<&ProviderModelRoute> {
        if let Some(bid) = bid_id.filter(|b| !b.is_empty()) {
            let bid_lower = bid.to_ascii_lowercase();
            if let Some(r) = self
                .models
                .iter()
                .find(|m| !m.bid_id.is_empty() && m.bid_id.to_ascii_lowercase() == bid_lower)
            {
                return Some(r);
            }
        }
        if let Some(model) = requested_model.filter(|m| !m.is_empty()) {
            let model_lower = model.to_ascii_lowercase();
            if let Some(r) = self.models.iter().find(|m| {
                m.morpheus_model.to_ascii_lowercase() == model_lower
                    || m.upstream_model.to_ascii_lowercase() == model_lower
            }) {
                return Some(r);
            }
        }
        // Fallback: wildcard route (empty bid_id) or first route when chain verify is off.
        self.models
            .iter()
            .find(|m| m.bid_id.is_empty())
            .or_else(|| {
                (!self.verify_on_chain)
                    .then(|| self.models.first())
                    .flatten()
            })
    }

    /// Generate a well-commented starter `provider.toml` template.
    pub fn starter_toml() -> &'static str {
        r#"# Pistachio Morpheus Provider Node Configuration
# Proxies Morpheus P2P MOR-RPC TCP sessions to any OpenAI-compatible HTTP API.
#
# SECURITY: Never commit private keys or API keys to git. Keep secrets in env
# vars (PROVIDER_PRIVATE_KEY, UPSTREAM_API_KEY / OPENAI_API_KEY) and back up
# any funded wallet key in your encrypted vault before sending ETH or MOR.

listen = "0.0.0.0:3333"
health_listen = "127.0.0.1:3334"
public_endpoint = "your-node.example.com:3333"
chain_id = 8453
max_concurrent = 16
verify_on_chain = true
timestamp_skew_secs = 300

# Provider wallet private key (prefer env var PROVIDER_PRIVATE_KEY)
private_key = "${PROVIDER_PRIVATE_KEY}"

# Optional: override Base RPC (omit to use Pistachio's zero-cost free RPC pool)
# rpc_url = "http://127.0.0.1:8545"

[upstream]
# Any OpenAI-compatible /v1 API:
#   OpenAI:     https://api.openai.com/v1
#   OpenRouter: https://openrouter.ai/api/v1
#   Together:   https://api.together.xyz/v1
#   Fireworks:  https://api.fireworks.ai/inference/v1
#   Ollama:     http://127.0.0.1:11434/v1
#   vLLM:       http://127.0.0.1:8000/v1
base_url = "https://api.openai.com/v1"
api_key = "${UPSTREAM_API_KEY}"
timeout_secs = 180

# Optional extra headers (e.g. for OpenRouter attribution):
# [upstream.extra_headers]
# HTTP-Referer = "https://your-node.example.com"
# X-Title = "My Morpheus Provider"

[[models]]
# Replace bid_id after running `pistachio provider post-bid`
bid_id = "0x0000000000000000000000000000000000000000000000000000000000000000"
morpheus_model = "llama-3.3-70b"
upstream_model = "gpt-4o-mini"
price_mor_per_day = 0.5
"#
    }
}
