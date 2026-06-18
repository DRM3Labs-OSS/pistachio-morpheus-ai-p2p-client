//! Configuration management.

use crate::error::Result;
use crate::rpc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha3::Digest;

mod accessors;

/// SDK configuration.
///
/// Direct to contracts on Base - no proxy, no router service.
///
/// The SDK uses an RPC failover pool that cycles through free RPCs first,
/// then falls back to a user-provided RPC (e.g., Alchemy) if set.
///
/// All state — marketplace data (providers, bids, models) and user-specific
/// data (sessions, balances) — is read directly from Base-chain contracts via
/// RPC. The chain is the source of truth; there is no intermediate cache.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Config {
    /// Staking wallet private key (secp256k1, for MOR staking on Base). Hex with 0x prefix.
    /// Required for full operation. Without it, SDK starts in limited mode (setup screen only).
    #[serde(skip_serializing)] // Never serialize private key
    pub private_key: Option<String>,

    /// DRM3 SDK API key. Required to unlock inference, session staking, and write operations.
    /// Auto-provisioned from wallet signature when private key is configured.
    #[serde(skip_serializing)] // Never serialize API key
    pub api_key: Option<String>,

    /// Wallet address (derived from private key if not provided)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallet_address: Option<String>,

    /// User-provided RPC URL (optional, appended to the failover pool).
    /// Kept as a single-URL shortcut. Full ordered lists come from
    /// `BASE_RPC_URLS` or the RPC settings UI and are loaded at server start
    /// via `Config::load_rpc_pool_urls()`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rpc_url: Option<String>,

    /// Optional ordered list of Base RPC URLs, in priority order. When set,
    /// overrides `rpc_url` and the crate defaults. Loaded from `BASE_RPC_URLS`
    /// env var or the SQLite RPC settings store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_rpc_urls: Option<Vec<String>>,

    /// Legacy field, unused. Kept for config file compatibility.
    #[serde(default = "default_cache_url")]
    pub cache_url: String,

    /// Diamond contract address on Base (SessionRouter, ProviderRegistry, etc.)
    pub diamond_address: String,

    /// MOR token contract address on Base
    pub mor_token_address: String,

    /// Max session duration in seconds (default: 7 days, but actual duration is usually much shorter based on stake-to-stipend conversion)
    #[serde(default = "default_session_duration")]
    pub session_duration_secs: u64,

    /// Auto-renew threshold in seconds (default: 1 hour)
    #[serde(default = "default_auto_renew_threshold")]
    pub auto_renew_threshold_secs: u64,

    /// Request timeout in milliseconds (default: 180s)
    #[serde(default = "default_request_timeout")]
    pub request_timeout_ms: u64,

    /// Session refresh interval in seconds (default: 5 minutes)
    /// Sessions are loaded once at startup, then refreshed in background.
    #[serde(default = "default_session_refresh_interval")]
    pub session_refresh_interval_secs: u64,
}

fn default_cache_url() -> String {
    String::new()
}

/// 7 days in seconds — max session duration cap (actual duration is much shorter due to stipend conversion).
const MAX_SESSION_DURATION_SECS: u64 = 7 * 24 * 60 * 60;

/// 10 minutes — opens replacement session before expiry for zero downtime.
const AUTO_RENEW_THRESHOLD_SECS: u64 = 10 * 60;

/// 180 seconds — outer timeout for inference requests.
const DEFAULT_REQUEST_TIMEOUT_MS: u64 = 180_000;

/// 5 minutes — background session refresh interval.
const DEFAULT_SESSION_REFRESH_SECS: u64 = 5 * 60;

fn default_session_duration() -> u64 {
    MAX_SESSION_DURATION_SECS
}

fn default_auto_renew_threshold() -> u64 {
    AUTO_RENEW_THRESHOLD_SECS
}

fn default_request_timeout() -> u64 {
    DEFAULT_REQUEST_TIMEOUT_MS
}

fn default_session_refresh_interval() -> u64 {
    DEFAULT_SESSION_REFRESH_SECS
}

impl Config {
    /// Load configuration from environment variables.
    ///
    /// Direct to contracts - no proxy, no router URLs.
    ///
    /// Private key is **required** for full operation. Without it, SDK starts in
    /// limited mode (serves the setup screen only). Inference, staking, and
    /// marketplace data all require a wallet for DRM3 Auth signing.
    ///
    /// RPC endpoints come from `BASE_RPC_URLS` (comma-separated) or the
    /// settings UI store. Marketplace data (providers, bids, models) is read
    /// directly from Base-chain contracts via RPC.
    pub fn from_env() -> Result<Self> {
        // Load .env file if present
        dotenvy::dotenv().ok();

        // Private key is optional at config level — required for full operation.
        // Validate format if present so a corrupt config.toml doesn't silently fail.
        let private_key = std::env::var("PISTACHIO_PRIVATE_KEY").ok().and_then(|pk| {
            let clean = pk.trim().strip_prefix("0x").unwrap_or(pk.trim());
            if clean.len() == 64 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
                Some(pk)
            } else if !pk.trim().is_empty() {
                tracing::error!(
                    "Invalid private key in config (expected 0x + 64 hex chars, got {} chars). \
                     Please re-enter with: pistachio config set private-key",
                    pk.trim().len()
                );
                None
            } else {
                None
            }
        });

        // API key — required for inference and staking operations
        let api_key = std::env::var("PISTACHIO_API_KEY").ok();

        // Wallet address: from env var, or derive from private key
        let wallet_address = std::env::var("PISTACHIO_WALLET_ADDRESS").ok().or_else(|| {
            // Derive from private key if not explicitly set
            let pk = private_key.as_deref()?;
            let pk_clean = pk.strip_prefix("0x").unwrap_or(pk);
            let pk_bytes = hex::decode(pk_clean).ok()?;
            let key = k256::ecdsa::SigningKey::from_bytes((&pk_bytes[..]).into()).ok()?;
            let pubkey = key.verifying_key().to_encoded_point(false);
            let hash = sha3::Keccak256::digest(&pubkey.as_bytes()[1..]);
            Some(format!("0x{}", hex::encode(&hash[12..])))
        });

        // Base RPC configuration. `BASE_RPC_URLS` (comma-separated) is the
        // only env var. The settings UI persists a full ordered list in
        // SQLite that takes precedence via `load_rpc_pool_urls()`.
        let rpc_url: Option<String> = None;
        let base_rpc_urls = rpc::parse_env_override();

        // Legacy field, unused. Kept empty for config-file compatibility.
        let cache_url = String::new();

        // Diamond contract address on Base (SessionRouter, ProviderRegistry, Marketplace, ModelRegistry)
        let diamond_address = std::env::var("MORPHEUS_DIAMOND_ADDRESS")
            .unwrap_or_else(|_| "0x6aBE1d282f72B474E54527D93b979A4f64d3030a".to_string());

        // MOR token contract on Base
        let mor_token_address = std::env::var("PISTACHIO_TOKEN_ADDRESS")
            .unwrap_or_else(|_| "0x7431aDa8a591C955a994a21710752EF9b882b8e3".to_string());

        let session_duration_secs = std::env::var("MORPHEUS_SESSION_DURATION")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(default_session_duration);

        let auto_renew_threshold_secs = std::env::var("MORPHEUS_AUTO_RENEW_THRESHOLD")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(default_auto_renew_threshold);

        let request_timeout_ms = std::env::var("MORPHEUS_REQUEST_TIMEOUT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(default_request_timeout);

        let session_refresh_interval_secs = std::env::var("MORPHEUS_SESSION_REFRESH_INTERVAL")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(default_session_refresh_interval);

        Ok(Self {
            private_key,
            api_key,
            wallet_address,
            rpc_url,
            base_rpc_urls,
            cache_url,
            diamond_address,
            mor_token_address,
            session_duration_secs,
            auto_renew_threshold_secs,
            request_timeout_ms,
            session_refresh_interval_secs,
        })
    }
}
