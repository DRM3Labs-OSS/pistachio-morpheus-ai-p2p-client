//! Balance and session types for the chain-only wallet reader.

use std::time::SystemTime;

use alloy::primitives::U256;

/// Where the balance numbers came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BalanceSource {
    /// All balance sub-reads succeeded this call.
    Chain,
    /// Chain read partially degraded — either a sub-read failed (e.g.
    /// stakes-on-hold unavailable because no signing client), or this
    /// response is from a stale chain cache because the live read failed.
    /// Age is in `read_at`.
    ChainPartial,
}

impl BalanceSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            BalanceSource::Chain => "chain",
            BalanceSource::ChainPartial => "chain_partial",
        }
    }
}

/// Balance snapshot. No session-derived fields — those come from
/// `/admin/api/sessions` and the receipts store.
#[derive(Debug, Clone)]
pub struct WalletState {
    pub address: String,
    /// Free MOR in the wallet (decimal string, e.g. "3.2584").
    pub mor: String,
    /// Available to withdraw from the 24h-hold bucket (decimal MOR string).
    pub mor_on_hold_withdrawable: String,
    /// Still in the 24h-hold window (decimal MOR string).
    pub mor_on_hold_locked: String,
    pub source: BalanceSource,
    pub read_at: SystemTime,
}

/// A single on-chain session, paired with its stake. IDs are raw bytes;
/// format with `format!("0x{}", hex::encode(id))` for logging / JSON.
///
/// Prefer this paired shape over parallel `Vec<[u8;32]>` + `Vec<U256>`:
/// index drift between the two was the cause of the v0.11.12 → v0.11.16
/// accounting regression arc.
#[derive(Debug, Clone)]
pub struct EnumeratedSession {
    pub id: [u8; 32],
    pub stake: U256,
    pub model_id: [u8; 32],
    pub bid_id: [u8; 32],
    pub ends_at: u64,
}

/// On-chain session enumeration result. Returned by `enumerate_sessions()`
/// for the expired-reclaim path.
#[derive(Debug, Clone, Default)]
pub struct SessionEnumeration {
    pub active: Vec<EnumeratedSession>,
    pub claimable: Vec<EnumeratedSession>,
    /// True if at least one `getUserSessions` page or `get_session_raw`
    /// failed; the sets are best-effort.
    pub partial: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balance_source_strings() {
        assert_eq!(BalanceSource::Chain.as_str(), "chain");
        assert_eq!(BalanceSource::ChainPartial.as_str(), "chain_partial");
    }
}
