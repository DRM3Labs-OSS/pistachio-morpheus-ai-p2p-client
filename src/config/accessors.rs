//! Derived accessors on `Config`: key checks, RPC pools, and durations.

use std::sync::Arc;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::rpc::{self, RpcPool};

use super::Config;

impl Config {
    /// Whether a staking wallet private key is configured (wallet mode).
    pub fn has_wallet(&self) -> bool {
        self.private_key.is_some()
    }

    /// Whether the SDK has an API key (unlocks inference and staking).
    pub fn has_api_key(&self) -> bool {
        self.api_key.is_some()
    }

    /// Whether the SDK is fully configured (both keys present).
    pub fn is_fully_configured(&self) -> bool {
        self.has_wallet() && self.has_api_key()
    }

    /// Get private key, returning an error if not configured.
    pub fn require_private_key(&self) -> Result<&str> {
        self.private_key.as_deref().ok_or_else(|| {
            Error::config("Staking wallet not configured. Run: pistachio config set private-key")
        })
    }

    /// Get API key, returning an error if not configured.
    pub fn require_api_key(&self) -> Result<&str> {
        self.api_key
            .as_deref()
            .ok_or_else(|| Error::config("DRM3 API key not configured. Connect your staking wallet (pistachio config set private-key) and restart — key is auto-provisioned."))
    }

    pub fn has_user_rpc(&self) -> bool {
        if let Some(list) = self.base_rpc_urls.as_ref() {
            if list.iter().any(|u| !u.trim().is_empty()) {
                return true;
            }
        }
        if let Some(ref url) = self.rpc_url {
            if !url.trim().is_empty() {
                return true;
            }
        }
        false
    }

    pub fn config_path(&self) -> std::path::PathBuf {
        let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        let pistachio = home.join(".pistachio").join("config.toml");
        if pistachio.exists() {
            return pistachio;
        }
        let mor = home.join(".mor").join("config.toml");
        if mor.exists() {
            return mor;
        }
        pistachio
    }

    /// Create an RPC failover pool from this config.
    ///
    /// Resolution order (first match wins):
    /// 1. `base_rpc_urls` — populated from `BASE_RPC_URLS` env or the SQLite
    ///    RPC settings store. Used verbatim.
    /// 2. `rpc_url` — legacy single-URL override appended to the default list.
    /// 3. Crate default list (free Base RPCs).
    pub fn create_rpc_pool(&self) -> Arc<RpcPool> {
        if let Some(list) = self.base_rpc_urls.as_ref().filter(|v| !v.is_empty()) {
            return Arc::new(RpcPool::with_urls(list.clone()));
        }
        Arc::new(RpcPool::new(self.rpc_url.clone()))
    }

    /// Build a capability-aware `drm3_rpc_pool::RpcPoolConfig` for the new
    /// async pool. Same precedence as `create_rpc_pool`.
    pub fn base_rpc_pool_config(&self) -> drm3_rpc_pool::RpcPoolConfig {
        if let Some(list) = self.base_rpc_urls.as_ref().filter(|v| !v.is_empty()) {
            return drm3_rpc_pool::RpcPoolConfig::from_urls(list.iter().cloned());
        }
        rpc::config_default_with_override(self.rpc_url.as_deref())
    }

    /// Get the current active RPC URL.
    ///
    /// Priority: base_rpc_urls[0] > rpc_url > DEFAULT_RPC_ENDPOINTS[0].
    pub fn get_rpc_url(&self) -> &str {
        if let Some(urls) = self.base_rpc_urls.as_ref() {
            if let Some(first) = urls.first() {
                if !first.is_empty() {
                    return first.as_str();
                }
            }
        }
        self.rpc_url
            .as_deref()
            .unwrap_or(crate::rpc::DEFAULT_RPC_ENDPOINTS[0])
    }

    /// Get request timeout as Duration.
    pub fn request_timeout(&self) -> Duration {
        Duration::from_millis(self.request_timeout_ms)
    }

    /// Get session duration as Duration.
    pub fn session_duration(&self) -> Duration {
        Duration::from_secs(self.session_duration_secs)
    }

    /// Get auto-renew threshold as Duration.
    pub fn auto_renew_threshold(&self) -> Duration {
        Duration::from_secs(self.auto_renew_threshold_secs)
    }

    /// Get session refresh interval as Duration.
    pub fn session_refresh_interval(&self) -> Duration {
        Duration::from_secs(self.session_refresh_interval_secs)
    }
}
