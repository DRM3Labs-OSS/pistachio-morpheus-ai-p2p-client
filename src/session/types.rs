//! Session type definitions.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Where this session's data came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SessionSource {
    /// Created on-chain, confirmed via tx receipt, but not yet seen in chain cache.
    Local,
    /// Loaded from chain cache (fully synced).
    Cached,
}

/// Session data (internal representation)
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SessionData {
    pub id: String,
    pub provider: String,
    pub model_id: String,
    pub model_name: Option<String>,
    pub bid_id: String,
    pub ends_at: u64,
    pub closed_at: u64,
    pub stake: u64,
}

/// Stats about session loading - tracks where MOR is locked
#[derive(Debug, Default)]
pub(crate) struct SessionLoadStats {
    pub(crate) active: usize,
    pub(crate) active_stake: f64,
    pub(crate) expired: usize,
    pub(crate) expired_stake: f64, // MOR that can be reclaimed!
    pub(crate) closed: usize,
    pub(crate) closed_stake: f64,
    pub(crate) parse_errors: usize,
}

/// A blockchain session (stake).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Session {
    /// Session ID on chain
    pub id: String,
    /// Provider address
    pub provider: String,
    /// Model this session is for
    pub model_id: String,
    /// Bid ID for this session
    pub bid_id: String,
    /// When session was opened (Unix timestamp)
    #[serde(default)]
    pub opened_at: u64,
    /// When session expires (Unix timestamp)
    pub expires_at: u64,
    /// Amount of MOR staked
    pub stake_amount: String,
    /// Price per second in wei (from bid)
    pub price_per_second: String,
    /// Provider endpoint URL known at stake time (e.g., "provider.mor.org:3333").
    /// Used for session.report at close time. The on-chain provider address
    /// may differ from the marketplace address — this field preserves the
    /// actual endpoint we talked to. See issue 008.
    #[serde(default)]
    pub provider_endpoint: String,
    /// Whether this session is currently handling an inference request.
    /// Prevents routing a second prompt to the same session, which would
    /// block at the provider's per-session semaphore instead of failing.
    #[serde(skip)]
    pub in_use: bool,
    /// Where this session data came from (local tx receipt vs cache)
    #[serde(default = "default_source")]
    pub source: SessionSource,
}

fn default_source() -> SessionSource {
    SessionSource::Cached
}

/// Minimum age in seconds before a locally-created session is used for inference.
/// Gives the provider time to sync the new session from chain (~2 blocks on Base).
/// 30s is validated by canary tests — inference succeeds reliably at this window.
const SESSION_SYNC_COOLDOWN_SECS: u64 = 30;

impl Session {
    /// Check if session has been synced by the provider (not too freshly created).
    /// Cached sessions (from chain) are always considered synced.
    pub fn is_synced(&self) -> bool {
        if self.source == SessionSource::Cached {
            return true;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        now.saturating_sub(self.opened_at) >= SESSION_SYNC_COOLDOWN_SECS
    }

    /// Seconds until this session exits the post-stake sync cooldown. Returns 0
    /// for cached sessions and for local sessions already past the cooldown.
    pub fn cooldown_remaining_secs(&self) -> u64 {
        if self.source == SessionSource::Cached {
            return 0;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let age = now.saturating_sub(self.opened_at);
        SESSION_SYNC_COOLDOWN_SECS.saturating_sub(age)
    }

    /// Check if session is expired.
    pub fn is_expired(&self) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.expires_at < now
    }

    /// Check if session should be renewed (within threshold of expiry).
    pub fn should_renew(&self, threshold_secs: u64) -> bool {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.expires_at < now + threshold_secs
    }

    /// Seconds until expiry.
    pub fn seconds_until_expiry(&self) -> i64 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.expires_at as i64 - now as i64
    }

    pub fn phase(&self) -> SessionPhase {
        if self.is_expired() {
            return SessionPhase::Expired;
        }
        if self.source == SessionSource::Local && self.cooldown_remaining_secs() > 0 {
            return SessionPhase::Cooldown;
        }
        // 120s renewal window matches the plan manager's renew threshold
        if self.should_renew(120) {
            return SessionPhase::Expiring;
        }
        SessionPhase::Active
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionPhase {
    Cooldown,
    Active,
    Expiring,
    Expired,
}

/// Expired session info for reclaiming MOR
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpiredSession {
    pub id: String,
    pub model_id: String,
    pub provider: String,
    pub stake_mor: f64,
    pub expired_hours_ago: u64,
}
