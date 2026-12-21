//! Persistent client-side provider reputation tracking.
//!
//! Because Morpheus does not yet enforce long-term provider SLAs or fast
//! on-chain dispute resolution, Pistachio scores every provider locally from
//! real observed behavior:
//! - **Close-report reliability** (`signed_closes` vs `dispute_closes`):
//!   providers that repeatedly fail to sign `session.report` (triggering the
//!   ~24h dispute hold) are automatically quarantined for 24 hours.
//! - **Stream reliability** (`stream_successes` vs `stream_failures` /
//!   `consecutive_stream_failures`): flaky hosts enter a 15-minute cooldown
//!   so Auto-Staker and pre-token failover steer around them.
//! - **Observed speed** (`ewma_ttft_ms`, `ewma_tps`): rewards responsive hosts.
//!
//! All reads are served from an in-memory `RwLock` map with atomic JSON
//! persistence at `~/.pistachio/provider_reputation.json`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

/// Default neutral score assigned to providers with no local history yet.
pub const DEFAULT_REPUTATION_SCORE: f64 = 75.0;
const DISPUTE_QUARANTINE_SECS: i64 = 24 * 3600;
const STREAM_FAIL_QUARANTINE_SECS: i64 = 15 * 60;
const CONSECUTIVE_DISPUTES_FOR_QUARANTINE: u32 = 2;
const CONSECUTIVE_STREAM_FAILS_FOR_QUARANTINE: u32 = 4;
const EWMA_ALPHA: f64 = 0.25;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderReputation {
    pub provider: String,
    pub signed_closes: u64,
    pub dispute_closes: u64,
    pub consecutive_disputes: u32,
    pub stream_successes: u64,
    pub stream_failures: u64,
    pub consecutive_stream_failures: u32,
    pub ewma_ttft_ms: f64,
    pub ewma_tps: f64,
    pub quarantined_until: Option<i64>,
    pub quarantine_reason: Option<String>,
    pub last_updated: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderReputationView {
    pub provider: String,
    pub score: f64,
    pub quarantined: bool,
    pub quarantined_until: Option<i64>,
    pub quarantine_reason: Option<String>,
    pub signed_closes: u64,
    pub dispute_closes: u64,
    pub signed_close_rate: Option<f64>,
    pub stream_successes: u64,
    pub stream_failures: u64,
    pub stream_success_rate: Option<f64>,
    pub ewma_ttft_ms: f64,
    pub ewma_tps: f64,
    pub last_updated: i64,
}

impl ProviderReputation {
    pub fn new(provider: &str, now: i64) -> Self {
        Self {
            provider: provider.to_lowercase(),
            last_updated: now,
            ..Default::default()
        }
    }

    pub fn is_quarantined_at(&self, now: i64) -> bool {
        self.quarantined_until.is_some_and(|until| until > now)
    }

    /// Composite reputation score in `[0.0, 100.0]`.
    pub fn score_at(&self, now: i64) -> f64 {
        if self.is_quarantined_at(now) {
            return 0.0;
        }
        let mut score = DEFAULT_REPUTATION_SCORE;

        let total_closes = self.signed_closes + self.dispute_closes;
        if total_closes > 0 {
            let signed_ratio = self.signed_closes as f64 / total_closes as f64;
            let dispute_ratio = 1.0 - signed_ratio;
            // Heavy penalty for missing close reports (24h lock risk), bonus for clean closes.
            score -= dispute_ratio * 45.0;
            score -= (self.consecutive_disputes as f64) * 15.0;
            if self.dispute_closes == 0 {
                score += (self.signed_closes.min(5) as f64) * 2.0;
            }
        }

        let total_streams = self.stream_successes + self.stream_failures;
        if total_streams > 0 {
            let success_ratio = self.stream_successes as f64 / total_streams as f64;
            score += (success_ratio - 0.7) * 35.0;
            score -= (self.consecutive_stream_failures as f64) * 6.0;
        }

        if self.ewma_ttft_ms > 0.0 {
            if self.ewma_ttft_ms <= 2_500.0 {
                score += 4.0;
            } else if self.ewma_ttft_ms >= 15_000.0 {
                score -= 10.0;
            }
        }
        if self.ewma_tps >= 60.0 {
            score += 4.0;
        }

        score.clamp(1.0, 100.0)
    }

    pub fn to_view(&self, now: i64) -> ProviderReputationView {
        let total_closes = self.signed_closes + self.dispute_closes;
        let total_streams = self.stream_successes + self.stream_failures;
        let quarantined = self.is_quarantined_at(now);
        ProviderReputationView {
            provider: self.provider.clone(),
            score: (self.score_at(now) * 10.0).round() / 10.0,
            quarantined,
            quarantined_until: if quarantined {
                self.quarantined_until
            } else {
                None
            },
            quarantine_reason: if quarantined {
                self.quarantine_reason.clone()
            } else {
                None
            },
            signed_closes: self.signed_closes,
            dispute_closes: self.dispute_closes,
            signed_close_rate: if total_closes > 0 {
                Some(self.signed_closes as f64 / total_closes as f64)
            } else {
                None
            },
            stream_successes: self.stream_successes,
            stream_failures: self.stream_failures,
            stream_success_rate: if total_streams > 0 {
                Some(self.stream_successes as f64 / total_streams as f64)
            } else {
                None
            },
            ewma_ttft_ms: self.ewma_ttft_ms.round(),
            ewma_tps: (self.ewma_tps * 10.0).round() / 10.0,
            last_updated: self.last_updated,
        }
    }
}

fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}

fn store_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    #[cfg(feature = "serve")]
    {
        let home = dirs::home_dir()?;
        Some(home.join(".pistachio").join("provider_reputation.json"))
    }
    #[cfg(not(feature = "serve"))]
    {
        None
    }
}

fn store() -> &'static RwLock<HashMap<String, ProviderReputation>> {
    static STORE: OnceLock<RwLock<HashMap<String, ProviderReputation>>> = OnceLock::new();
    STORE.get_or_init(|| {
        let initial = store_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<HashMap<String, ProviderReputation>>(&raw).ok())
            .unwrap_or_default();
        RwLock::new(initial)
    })
}

fn persist_snapshot(map: &HashMap<String, ProviderReputation>) {
    let Some(path) = store_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(map) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

/// Record whether a session close obtained a provider-signed `session.report`.
pub fn record_close_report(provider: &str, signed: bool) {
    let key = provider.trim().to_lowercase();
    if key.is_empty() {
        return;
    }
    let now = now_unix();
    let snapshot = {
        let mut map = store().write().unwrap_or_else(|e| e.into_inner());
        let entry = map
            .entry(key.clone())
            .or_insert_with(|| ProviderReputation::new(&key, now));
        entry.last_updated = now;
        if signed {
            entry.signed_closes += 1;
            entry.consecutive_disputes = 0;
            // Clear a dispute quarantine once the provider signs cleanly again.
            if entry
                .quarantine_reason
                .as_deref()
                .is_some_and(|r| r.contains("close report"))
            {
                entry.quarantined_until = None;
                entry.quarantine_reason = None;
            }
        } else {
            entry.dispute_closes += 1;
            entry.consecutive_disputes += 1;
            let total_closes = entry.signed_closes + entry.dispute_closes;
            let signed_rate = entry.signed_closes as f64 / total_closes.max(1) as f64;
            if entry.consecutive_disputes >= CONSECUTIVE_DISPUTES_FOR_QUARANTINE
                || (entry.dispute_closes >= 3 && signed_rate < 0.5)
            {
                entry.quarantined_until = Some(now + DISPUTE_QUARANTINE_SECS);
                entry.quarantine_reason = Some(format!(
                    "Repeated missing close reports ({} dispute close(s); risks 24h hold)",
                    entry.dispute_closes
                ));
                tracing::warn!(
                    "Provider reputation: quarantining {} for 24h after {} dispute close(s)",
                    key,
                    entry.dispute_closes
                );
            }
        }
        map.clone()
    };
    persist_snapshot(&snapshot);
}

/// Record a successful inference request/stream on `provider`.
pub fn record_stream_success(provider: &str, ttft_ms: f64, tps: f64) {
    let key = provider.trim().to_lowercase();
    if key.is_empty() {
        return;
    }
    let now = now_unix();
    let snapshot = {
        let mut map = store().write().unwrap_or_else(|e| e.into_inner());
        let entry = map
            .entry(key.clone())
            .or_insert_with(|| ProviderReputation::new(&key, now));
        entry.last_updated = now;
        entry.stream_successes += 1;
        entry.consecutive_stream_failures = 0;
        if ttft_ms > 0.0 {
            entry.ewma_ttft_ms = if entry.ewma_ttft_ms <= 0.0 {
                ttft_ms
            } else {
                entry.ewma_ttft_ms * (1.0 - EWMA_ALPHA) + ttft_ms * EWMA_ALPHA
            };
        }
        if tps > 0.0 {
            entry.ewma_tps = if entry.ewma_tps <= 0.0 {
                tps
            } else {
                entry.ewma_tps * (1.0 - EWMA_ALPHA) + tps * EWMA_ALPHA
            };
        }
        if entry
            .quarantine_reason
            .as_deref()
            .is_some_and(|r| r.contains("stream failures"))
        {
            entry.quarantined_until = None;
            entry.quarantine_reason = None;
        }
        map.clone()
    };
    persist_snapshot(&snapshot);
}

/// Record a failed inference request/stream (pre-token error, drop, or timeout).
pub fn record_stream_failure(provider: &str) {
    let key = provider.trim().to_lowercase();
    if key.is_empty() {
        return;
    }
    let now = now_unix();
    let snapshot = {
        let mut map = store().write().unwrap_or_else(|e| e.into_inner());
        let entry = map
            .entry(key.clone())
            .or_insert_with(|| ProviderReputation::new(&key, now));
        entry.last_updated = now;
        entry.stream_failures += 1;
        entry.consecutive_stream_failures += 1;
        if entry.consecutive_stream_failures >= CONSECUTIVE_STREAM_FAILS_FOR_QUARANTINE
            && !entry.is_quarantined_at(now)
        {
            entry.quarantined_until = Some(now + STREAM_FAIL_QUARANTINE_SECS);
            entry.quarantine_reason = Some(format!(
                "{} consecutive stream failures (15m cooldown)",
                entry.consecutive_stream_failures
            ));
            tracing::warn!(
                "Provider reputation: cooling down {} for 15m after {} consecutive stream failures",
                key,
                entry.consecutive_stream_failures
            );
        }
        map.clone()
    };
    persist_snapshot(&snapshot);
}

/// Current composite reputation score for `provider` (`0.0` if quarantined).
pub fn score_for(provider: &str) -> f64 {
    let key = provider.trim().to_lowercase();
    let now = now_unix();
    let map = store().read().unwrap_or_else(|e| e.into_inner());
    map.get(&key)
        .map(|rep| rep.score_at(now))
        .unwrap_or(DEFAULT_REPUTATION_SCORE)
}

/// Returns `true` if `provider` is actively quarantined right now.
pub fn is_quarantined(provider: &str) -> bool {
    let key = provider.trim().to_lowercase();
    let now = now_unix();
    let map = store().read().unwrap_or_else(|e| e.into_inner());
    map.get(&key).is_some_and(|rep| rep.is_quarantined_at(now))
}

/// Snapshot all tracked provider reputations sorted highest-score first.
pub fn list_views() -> Vec<ProviderReputationView> {
    let now = now_unix();
    let map = store().read().unwrap_or_else(|e| e.into_inner());
    let mut views: Vec<ProviderReputationView> = map.values().map(|r| r.to_view(now)).collect();
    views.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.provider.cmp(&b.provider))
    });
    views
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_dispute_closes_quarantine_provider_and_signed_close_recovers() {
        let prov = "0xdeadbeef00000000000000000000000000000001";
        assert!(!is_quarantined(prov));
        assert_eq!(score_for(prov), DEFAULT_REPUTATION_SCORE);

        record_close_report(prov, false);
        assert!(!is_quarantined(prov));
        assert!(score_for(prov) < DEFAULT_REPUTATION_SCORE);

        record_close_report(prov, false);
        assert!(is_quarantined(prov));
        assert_eq!(score_for(prov), 0.0);

        record_close_report(prov, true);
        assert!(!is_quarantined(prov));
        assert!(score_for(prov) > 0.0);
    }

    #[test]
    fn consecutive_stream_failures_trigger_cooldown_and_fast_success_boosts_score() {
        let fast = "0xdeadbeef00000000000000000000000000000002";
        let flaky = "0xdeadbeef00000000000000000000000000000003";

        for _ in 0..3 {
            record_stream_success(fast, 800.0, 140.0);
        }
        assert!(score_for(fast) > DEFAULT_REPUTATION_SCORE);

        for _ in 0..4 {
            record_stream_failure(flaky);
        }
        assert!(is_quarantined(flaky));
        assert_eq!(score_for(flaky), 0.0);

        record_stream_success(flaky, 1200.0, 80.0);
        assert!(!is_quarantined(flaky));
        assert!(score_for(fast) > score_for(flaky));
    }
}
