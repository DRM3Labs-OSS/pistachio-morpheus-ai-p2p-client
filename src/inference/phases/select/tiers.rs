//! Session selection tiers and the no-session error builder.

use std::collections::{HashMap, HashSet};

use crate::error::Error;

static SESSION_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(super) fn try_tier1_known_endpoint(
    pool: &mut crate::session::pool::SessionPool,
    bucket_key: &Option<String>,
    endpoints_snap: &HashMap<String, String>,
    inflight_snap: &HashSet<String>,
) -> Option<(String, String, String, String)> {
    let key = bucket_key.as_ref()?;
    let sessions = pool.sessions.get_mut(key)?;
    let eligible: Vec<usize> = sessions
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let has_endpoint = endpoints_snap.contains_key(&s.provider.to_lowercase())
                && s.provider != "unknown"
                && !s.provider.starts_with("0x00000000");
            has_endpoint
                && !s.is_expired()
                && !s.in_use
                && s.is_synced()
                && !inflight_snap.contains(&s.id)
        })
        .map(|(i, _)| i)
        .collect();
    if eligible.is_empty() {
        return None;
    }
    let pick = SESSION_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % eligible.len();
    let idx = eligible[pick];
    let s = &mut sessions[idx];
    s.in_use = true;
    Some((
        s.id.clone(),
        s.provider.clone(),
        s.bid_id.clone(),
        s.stake_amount.clone(),
    ))
}

pub(super) fn try_tier2_known_provider(
    pool: &mut crate::session::pool::SessionPool,
    bucket_key: &Option<String>,
    inflight_snap: &HashSet<String>,
) -> Option<(String, String, String, String)> {
    let key = bucket_key.as_ref()?;
    let found = pool.sessions.get_mut(key).and_then(|sessions| {
        sessions.iter_mut().rev().find(|s| {
            s.provider != "unknown"
                && !s.provider.starts_with("0x00000000")
                && !s.is_expired()
                && !s.in_use
                && !inflight_snap.contains(&s.id)
        })
    });
    if let Some(s) = found {
        s.in_use = true;
        Some((
            s.id.clone(),
            s.provider.clone(),
            s.bid_id.clone(),
            s.stake_amount.clone(),
        ))
    } else {
        None
    }
}

pub(super) fn try_tier3_any(
    pool: &mut crate::session::pool::SessionPool,
    bucket_key: &Option<String>,
    endpoints_snap: &HashMap<String, String>,
    inflight_snap: &HashSet<String>,
) -> Option<(String, String, String, String)> {
    let key = bucket_key.as_ref()?;
    let found = pool.sessions.get_mut(key).and_then(|sessions| {
        sessions.iter_mut().rev().find(|s| {
            !s.is_expired() && !s.in_use && s.is_synced() && !inflight_snap.contains(&s.id)
        })
    });
    if let Some(s) = found {
        s.in_use = true;
        let provider = if s.provider == "unknown" || s.provider.starts_with("0x00000000") {
            endpoints_snap
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| s.provider.clone())
        } else {
            s.provider.clone()
        };
        Some((
            s.id.clone(),
            provider,
            s.bid_id.clone(),
            s.stake_amount.clone(),
        ))
    } else {
        None
    }
}

pub(super) fn build_no_session_error(
    pool: &crate::session::pool::SessionPool,
    bucket_key: &Option<String>,
    model_name: &str,
) -> Error {
    let sessions = bucket_key.as_ref().and_then(|k| pool.sessions.get(k));
    let total_sessions = sessions.map(|v| v.len()).unwrap_or(0);
    let expired_count = sessions
        .map(|v| v.iter().filter(|s| s.is_expired()).count())
        .unwrap_or(0);
    let in_use_count = sessions
        .map(|v| v.iter().filter(|s| s.in_use && !s.is_expired()).count())
        .unwrap_or(0);
    let cooldown_sessions: Vec<u64> = sessions
        .map(|v| {
            v.iter()
                .filter(|s| !s.is_expired() && !s.in_use && !s.is_synced())
                .map(|s| s.cooldown_remaining_secs())
                .collect()
        })
        .unwrap_or_default();

    if total_sessions > 0 && expired_count == total_sessions {
        return Error::sdk(
            "sessions_expired",
            format!(
                "All {} sessions have expired. Open new sessions with: pistachio session open <model> --stake <amount>",
                total_sessions
            ),
        );
    }
    if in_use_count > 0 {
        return Error::sdk(
            "all_lanes_busy",
            format!(
                "All {} lane(s) for {} are busy. {} in use, {} expired.",
                total_sessions, model_name, in_use_count, expired_count
            ),
        );
    }
    if !cooldown_sessions.is_empty() {
        let remaining = cooldown_sessions.iter().min().copied().unwrap_or(0);
        return Error::sdk(
            "sessions_in_cooldown",
            format!(
                "Session for {} is syncing with the provider (~{}s remaining). This is normal right after a stake — retry in a moment.",
                model_name, remaining
            ),
        );
    }
    Error::sdk(
        "no_session",
        format!(
            "No active session for model {}. Open one with: pistachio session open {} --stake 1",
            model_name, model_name
        ),
    )
}
