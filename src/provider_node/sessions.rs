//! Active session tracking, on-chain session verification, and per-session
//! inference telemetry (TTFT, TPS, token counts) for `session.report`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::sync::RwLock;

use crate::contracts::{hex_to_bytes32, ContractClient};
use crate::error::{Error, Result};

/// Re-verify cached on-chain session `closed_at` status after this many seconds
/// so an early on-chain session close cannot continue consuming paid upstream tokens.
const SESSION_REVERIFY_SECS: u64 = 60;

/// Verified session metadata + accumulated performance metrics for `session.report`.
#[derive(Debug, Clone)]
pub struct TrackedSession {
    pub session_id: String,
    pub user_address: String,
    pub bid_id: String,
    pub ends_at: u64,
    pub verified_at: u64,
    pub prompt_count: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_ttft_ms: u64,
    pub total_tps_scaled_1000: u64,
}

impl TrackedSession {
    pub fn avg_ttft_ms(&self) -> u32 {
        if self.prompt_count == 0 {
            return 0;
        }
        (self.total_ttft_ms / self.prompt_count).min(u32::MAX as u64) as u32
    }

    pub fn avg_tps_scaled_1000(&self) -> u32 {
        if self.prompt_count == 0 {
            return 0;
        }
        (self.total_tps_scaled_1000 / self.prompt_count).min(u32::MAX as u64) as u32
    }
}

/// Metrics produced by a single proxied prompt execution.
#[derive(Debug, Clone, Copy, Default)]
pub struct PromptMetrics {
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub ttft_ms: u32,
    pub tps_scaled_1000: u32,
}

pub struct SessionTracker {
    provider_address: String,
    verify_on_chain: bool,
    contracts: Option<Arc<ContractClient>>,
    sessions: RwLock<HashMap<String, TrackedSession>>,
    /// Client ECIES pubkeys remembered from `session.request` keyed by lowercase user address.
    user_pubkeys: RwLock<HashMap<String, String>>,
}

impl SessionTracker {
    pub fn new(
        provider_address: String,
        verify_on_chain: bool,
        contracts: Option<Arc<ContractClient>>,
    ) -> Self {
        Self {
            provider_address: provider_address.to_ascii_lowercase(),
            verify_on_chain,
            contracts,
            sessions: RwLock::new(HashMap::new()),
            user_pubkeys: RwLock::new(HashMap::new()),
        }
    }

    pub async fn remember_user_pubkey(&self, user: &str, pubkey_hex: &str) {
        if !user.is_empty() && !pubkey_hex.is_empty() {
            self.user_pubkeys
                .write()
                .await
                .insert(user.to_ascii_lowercase(), pubkey_hex.to_string());
        }
    }

    pub async fn known_user_pubkey(&self, user: &str) -> Option<String> {
        self.user_pubkeys
            .read()
            .await
            .get(&user.to_ascii_lowercase())
            .cloned()
    }

    /// Verify that `session_id` is authorized for `caller_address` and return
    /// its `TrackedSession` (including `bid_id` for upstream model routing).
    pub async fn authorize_session(
        &self,
        session_id: &str,
        caller_address: &str,
        allow_expired_for_report: bool,
    ) -> Result<TrackedSession> {
        let sid_key = session_id.to_ascii_lowercase();
        let caller_lower = caller_address.to_ascii_lowercase();
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        // Check in-memory cache first.
        let cached = self.sessions.read().await.get(&sid_key).cloned();
        if let Some(existing) = cached.as_ref() {
            if existing.user_address != caller_lower {
                return Err(Error::sdk(
                    "unauthorized",
                    "Session does not belong to caller wallet",
                ));
            }
            if !allow_expired_for_report && existing.ends_at != 0 && existing.ends_at <= now_secs {
                return Err(Error::sdk("session_expired", "session expired"));
            }
            let fresh_enough = !self.verify_on_chain
                || allow_expired_for_report
                || now_secs.saturating_sub(existing.verified_at) < SESSION_REVERIFY_SECS;
            if fresh_enough {
                return Ok(existing.clone());
            }
        }

        if !self.verify_on_chain {
            let entry = TrackedSession {
                session_id: sid_key.clone(),
                user_address: caller_lower,
                bid_id: String::new(),
                ends_at: 0,
                verified_at: now_secs,
                prompt_count: 0,
                total_input_tokens: 0,
                total_output_tokens: 0,
                total_ttft_ms: 0,
                total_tps_scaled_1000: 0,
            };
            self.sessions.write().await.insert(sid_key, entry.clone());
            return Ok(entry);
        }

        // Verify directly against Base Diamond through Pistachio's free RPC pool.
        let contracts = self
            .contracts
            .as_ref()
            .ok_or_else(|| Error::sdk("rpc_unavailable", "Base RPC client not initialized"))?;
        let sid_bytes = hex_to_bytes32(&sid_key)?;
        let on_chain = contracts.get_session(sid_bytes).await.map_err(|e| {
            Error::sdk(
                "session_lookup",
                format!("session cannot be loaded from Base chain: {}", e),
            )
        })?;

        // Check `closed_at` before `provider` because `ContractClient::get_session`
        // intentionally skips `getBid` (leaving `provider == Address::ZERO`) for
        // already-closed historical sessions.
        if !on_chain.closed_at.is_zero() {
            self.sessions.write().await.remove(&sid_key);
            return Err(Error::sdk("session_closed", "Session is closed"));
        }

        let provider_on_chain = format!("{:?}", on_chain.provider).to_ascii_lowercase();
        if provider_on_chain != self.provider_address {
            return Err(Error::sdk(
                "wrong_provider",
                format!(
                    "Session belongs to provider {}, not {}",
                    provider_on_chain, self.provider_address
                ),
            ));
        }

        let user_on_chain = format!("{:?}", on_chain.user).to_ascii_lowercase();
        if user_on_chain != caller_lower {
            return Err(Error::sdk(
                "unauthorized",
                "Session user does not match request signature",
            ));
        }

        let ends_at: u64 = on_chain.ends_at.try_into().unwrap_or(0);
        if !allow_expired_for_report && ends_at <= now_secs {
            return Err(Error::sdk("session_expired", "session expired"));
        }

        let mut guard = self.sessions.write().await;
        let entry = if let Some(existing) = guard.get_mut(&sid_key) {
            existing.ends_at = ends_at;
            existing.verified_at = now_secs;
            existing.clone()
        } else {
            let fresh = TrackedSession {
                session_id: sid_key.clone(),
                user_address: user_on_chain,
                bid_id: format!("0x{}", hex::encode(on_chain.bid_id)),
                ends_at,
                verified_at: now_secs,
                prompt_count: 0,
                total_input_tokens: 0,
                total_output_tokens: 0,
                total_ttft_ms: 0,
                total_tps_scaled_1000: 0,
            };
            guard.insert(sid_key, fresh.clone());
            fresh
        };
        Ok(entry)
    }

    pub async fn record_prompt_metrics(&self, session_id: &str, m: PromptMetrics) {
        let sid_key = session_id.to_ascii_lowercase();
        let mut guard = self.sessions.write().await;
        if let Some(s) = guard.get_mut(&sid_key) {
            s.prompt_count += 1;
            s.total_input_tokens = s.total_input_tokens.saturating_add(m.input_tokens as u64);
            s.total_output_tokens = s.total_output_tokens.saturating_add(m.output_tokens as u64);
            s.total_ttft_ms = s.total_ttft_ms.saturating_add(m.ttft_ms as u64);
            s.total_tps_scaled_1000 = s
                .total_tps_scaled_1000
                .saturating_add(m.tps_scaled_1000 as u64);
        }
    }

    pub async fn tracked_count(&self) -> usize {
        self.sessions.read().await.len()
    }
}
