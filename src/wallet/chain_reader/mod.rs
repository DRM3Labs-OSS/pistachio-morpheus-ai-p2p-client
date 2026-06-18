//! Chain-only wallet balance reader.
//!
//! Authoritative source for the three balance-class numbers Pistachio shows:
//! free MOR, stakes-on-hold withdrawable, stakes-on-hold locked. Reads direct
//! from the Morpheus Diamond on Base and the MOR ERC-20. No chain
//! substitution, no session enumeration. Session counts and staked totals
//! live in `/admin/api/sessions` (receipts + chain), which is the single
//! source of truth for anything session-derived.
//!
//! `enumerate_sessions()` (separate from `read_atomic`) does the slow
//! `getUserSessions` + `get_session_raw` fan-out. Only the expired-sessions
//! reclaim handler needs it — the hot dashboard path stays sub-second.

mod enumerate;
mod helpers;
mod types;

pub use types::{BalanceSource, EnumeratedSession, SessionEnumeration, WalletState};

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use alloy::primitives::U256;
use tokio::sync::RwLock;

use crate::contracts::{ContractClient, SigningContractClient};
use crate::error::{Error, Result};

use helpers::wei_to_decimal;

/// How many session ids to request per `getUserSessions` call.
const PAGE_SIZE: u64 = 256;
// Per v0.12.1 demo regression: a wallet with 8,864 historical sessions (~35
// pages) was losing all 31 of its active sessions to truncation because the
// old MAX_PAGES=10 cap enumerated only 2,560 lex-sorted ids. The chain cache
// then published a `partial: true, active: 0` snapshot and the UI showed
// "0 MOR staked" alongside 44 MOR free — actual stake was ~1,550 MOR. Raise
// the cap high enough that gateway wallets with long histories are covered
// without breaking the "this is a hard ceiling, not a target" doctrine.
/// Hard cap on pages per enumeration call.
const MAX_PAGES: u64 = 80;
/// `get_session_raw` fan-out concurrency. Keep low to avoid rate-limiting
/// free RPC endpoints (publicnode, drpc cap at ~10-20 req/s).
const SESSION_FETCH_CONCURRENCY: usize = 4;
/// Hard timeout for a full `read_atomic` balance call. Balance is one
/// `balanceOf` + one `get_user_stakes_on_hold`; should finish well under 2s.
const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// If the cache is newer than this, return it without a refresh.
const CACHE_HOT_WINDOW: Duration = Duration::from_secs(1);

#[derive(Clone)]
struct CachedState {
    state: WalletState,
    at: Instant,
}

/// Chain-only wallet state reader. Cheap to clone. Construct once per
/// process per wallet.
pub struct WalletReader {
    pub(super) contracts: Arc<ContractClient>,
    /// Retained for API compatibility with older call sites. Hold-bucket reads
    /// now use the read-only contract client so they can use RPC fallback.
    signing: Option<Arc<SigningContractClient>>,
    pub(super) wallet: String,
    cache: Arc<RwLock<Option<CachedState>>>,
}

impl WalletReader {
    pub fn new(
        contracts: Arc<ContractClient>,
        signing: Option<Arc<SigningContractClient>>,
        wallet: impl Into<String>,
    ) -> Self {
        Self {
            contracts,
            signing,
            wallet: wallet.into(),
            cache: Arc::new(RwLock::new(None)),
        }
    }

    /// Fast balance read: `balanceOf` + `get_user_stakes_on_hold`. Sub-second
    /// on a warm RPC. Returns cached data inside `CACHE_HOT_WINDOW`,
    /// refreshes otherwise.
    ///
    /// If the live read fails, serves any prior cached snapshot regardless
    /// of age, labeled `ChainPartial`. Never returns chain numbers.
    pub async fn read_atomic(&self) -> Result<WalletState> {
        let now = Instant::now();
        {
            let guard = self.cache.read().await;
            if let Some(cached) = guard.as_ref() {
                if now.saturating_duration_since(cached.at) < CACHE_HOT_WINDOW {
                    return Ok(cached.state.clone());
                }
            }
        }

        let fresh = tokio::time::timeout(READ_TIMEOUT, self.read_fresh()).await;
        match fresh {
            Ok(Ok(state)) => {
                let mut guard = self.cache.write().await;
                *guard = Some(CachedState {
                    state: state.clone(),
                    at: now,
                });
                Ok(state)
            }
            Ok(Err(e)) => {
                let guard = self.cache.read().await;
                if let Some(cached) = guard.as_ref() {
                    tracing::warn!(
                        "WalletReader chain read failed ({e}); serving stale chain cache"
                    );
                    let mut stale = cached.state.clone();
                    stale.source = BalanceSource::ChainPartial;
                    return Ok(stale);
                }
                Err(e)
            }
            Err(_) => {
                let guard = self.cache.read().await;
                if let Some(cached) = guard.as_ref() {
                    tracing::warn!(
                        "WalletReader chain read timed out after {}s; serving stale chain cache",
                        READ_TIMEOUT.as_secs()
                    );
                    let mut stale = cached.state.clone();
                    stale.source = BalanceSource::ChainPartial;
                    return Ok(stale);
                }
                Err(Error::sdk(
                    "wallet_reader_timeout",
                    format!("Chain read exceeded {}s", READ_TIMEOUT.as_secs()),
                ))
            }
        }
    }

    /// Uncached balance read. Not for direct use — go through `read_atomic`.
    async fn read_fresh(&self) -> Result<WalletState> {
        let read_at = SystemTime::now();
        let mut partial = false;

        // 1. MOR free balance. Fatal if this fails.
        let mor_balance = self.contracts.get_mor_balance(&self.wallet).await?;

        // 2. Stakes-on-hold (24h-hold buckets). This is a read-only Diamond
        // call; use the fallback RPC pool instead of the signing client.
        let (on_hold_withdrawable_wei, on_hold_locked_wei) = {
            let _ = self.signing.as_ref();
            match self
                .contracts
                .get_user_stakes_on_hold_for(&self.wallet)
                .await
            {
                Ok(pair) => pair,
                Err(e) => {
                    tracing::warn!("get_user_stakes_on_hold failed: {e}");
                    partial = true;
                    (U256::ZERO, U256::ZERO)
                }
            }
        };

        let source = if partial {
            BalanceSource::ChainPartial
        } else {
            BalanceSource::Chain
        };

        Ok(WalletState {
            address: self.wallet.clone(),
            mor: wei_to_decimal(mor_balance),
            mor_on_hold_withdrawable: wei_to_decimal(on_hold_withdrawable_wei),
            mor_on_hold_locked: wei_to_decimal(on_hold_locked_wei),
            source,
            read_at,
        })
    }
}
