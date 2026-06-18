//! Provider types, constants, and blocklist.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Instant;

/// Consecutive failures before a provider enters blackout.
/// Set to 10 — with a single-provider network, aggressive blocking kills all inference.
/// 10 failures ≈ 3-4 users hitting a dead provider before we stop trying.
pub(crate) const CIRCUIT_BREAKER_THRESHOLD: u32 = 50;

/// Maximum blackout duration (5 minutes).
pub(crate) const MAX_BLACKOUT_SECS: u64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderState {
    Unknown,
    Healthy,
    Degraded,
    Blackout,
}

/// Per-provider failure state for the circuit breaker.
pub(crate) struct ProviderHealth {
    pub(crate) consecutive_failures: u32,
    pub(crate) last_failure: Instant,
}

impl ProviderHealth {
    /// Blackout duration doubles with each failure: 30s, 60s, 120s, 240s, capped at 300s.
    pub(crate) fn blackout_duration(&self) -> std::time::Duration {
        if self.consecutive_failures < CIRCUIT_BREAKER_THRESHOLD {
            return std::time::Duration::ZERO;
        }
        let exponent = self.consecutive_failures - CIRCUIT_BREAKER_THRESHOLD;
        let secs = (30u64 << exponent).min(MAX_BLACKOUT_SECS);
        std::time::Duration::from_secs(secs)
    }

    pub(crate) fn state(&self) -> ProviderState {
        if self.consecutive_failures == 0 {
            return ProviderState::Healthy;
        }
        if self.consecutive_failures < CIRCUIT_BREAKER_THRESHOLD {
            return ProviderState::Degraded;
        }
        // 50+ failures: blackout if within window, half-open (degraded) if expired
        if self.last_failure.elapsed() < self.blackout_duration() {
            ProviderState::Blackout
        } else {
            ProviderState::Degraded
        }
    }

    pub(crate) fn is_in_blackout(&self) -> bool {
        self.state() == ProviderState::Blackout
    }
}

/// Blocked provider endpoints (not responding to prompts)
/// These providers accept session.request but never respond to session.prompt
///
/// morpheus.lmn.lumerin.io - 2026-03-11: Accepts session.request, returns pubkey,
///   but never responds to session.prompt. Causes indefinite hangs.
/// chocolate-wren.vm.scrtlabs.com - 2026-03-11: Same issue as above.
pub(crate) fn blocked_endpoints() -> HashSet<&'static str> {
    let mut blocked = HashSet::new();
    blocked.insert("morpheus.lmn.lumerin.io");
    blocked.insert("chocolate-wren.vm.scrtlabs.com");
    blocked
}

/// Check if a provider endpoint is blocked.
/// Extracts the hostname from the endpoint URL and checks against the blocklist.
pub fn is_provider_blocked(endpoint: &str) -> bool {
    let blocked = blocked_endpoints();
    // Extract hostname: strip scheme, port, and path
    let host = endpoint
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split(':')
        .next()
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("");
    blocked.contains(host)
}

/// Provider info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub address: String,
    pub endpoint: String,
    pub stake: String,
}
