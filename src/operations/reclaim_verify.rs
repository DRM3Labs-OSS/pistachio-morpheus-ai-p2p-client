//! Pre-close on-chain verification for a reclaim candidate: confirms the
//! session exists, reconciles the stake from chain, detects stale (already
//! closed) rows and not-yet-expired sessions. Split out of `reclaim_close.rs`.

use std::sync::Arc;

use crate::logs::{info_with_trace, warn_with_trace, LogCategory};
use crate::MorpheusClient;

use super::reclaim_close::CandidateOutcome;
use super::reclaim_helpers::{get_session_with_retries, now_secs, short_id, ExpiredCandidate};

/// On success returns the (optional) chain session info and the stake reconciled
/// against chain. On failure returns the terminal `CandidateOutcome` the caller
/// should record for this candidate.
pub(super) async fn verify_chain_state(
    client: &Arc<MorpheusClient>,
    candidate: &ExpiredCandidate,
    session_bytes: [u8; 32],
    mut stake_mor: f64,
    trace: &Option<String>,
) -> Result<(Option<crate::contracts::SessionInfo>, f64), CandidateOutcome> {
    let session_hex = &candidate.session_id;

    let chain_result = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        get_session_with_retries(client, session_bytes),
    )
    .await;
    let chain_info = match chain_result {
        Ok(Ok(info)) => Some(info),
        Ok(Err(e)) => {
            if candidate.ends_at <= now_secs() && candidate.provider.is_some() {
                warn_with_trace(
                    LogCategory::Session,
                    format!(
                        "Chain verification for {} failed ({}); attempting close using claimable cache provider hint",
                        short_id(session_hex),
                        e
                    ),
                    trace.clone(),
                )
                .await;
                None
            } else {
                warn_with_trace(
                    LogCategory::Session,
                    format!(
                        "Skipping {}: could not verify on-chain session state: {}",
                        short_id(session_hex),
                        e
                    ),
                    trace.clone(),
                )
                .await;
                return Err(CandidateOutcome::Failed(serde_json::json!({
                    "sessionId": session_hex,
                    "stakeMor": format!("{:.4}", stake_mor),
                    "error": format!("Could not verify on-chain session state: {}", e),
                })));
            }
        }
        Err(_) => {
            warn_with_trace(
                LogCategory::Session,
                format!(
                    "Skipping {}: chain verification timed out after 60s",
                    short_id(session_hex),
                ),
                trace.clone(),
            )
            .await;
            return Err(CandidateOutcome::Failed(serde_json::json!({
                "sessionId": session_hex,
                "stakeMor": format!("{:.4}", stake_mor),
                "error": "Chain verification timed out after 60s",
            })));
        }
    };
    if let Some(ref chain_info) = chain_info {
        let chain_stake_mor = chain_info.stake.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
        if chain_stake_mor > 0.0 {
            stake_mor = chain_stake_mor;
        }
        if !chain_info.closed_at.is_zero() {
            info_with_trace(
                LogCategory::Session,
                format!(
                    "Stale chain row: {} already closed on-chain, removing from view (NOT reclaimed)",
                    short_id(session_hex)
                ),
                trace.clone(),
            )
            .await;
            let mut pool = client.session_manager.pool_mut().await;
            pool.remove_expired(session_hex);
            pool.suppress_closed_session(session_hex);
            client.chain_session_cache.invalidate();
            return Err(CandidateOutcome::StaleChainRow(serde_json::json!({
                "sessionId": session_hex,
                "stakeMor": format!("{:.4}", stake_mor),
                "reason": "already_closed_on_chain",
            })));
        }
    }

    let ends_at: u64 = chain_info
        .as_ref()
        .map(|info| info.ends_at.try_into().unwrap_or(u64::MAX))
        .unwrap_or(candidate.ends_at);
    if ends_at > now_secs() {
        warn_with_trace(
            LogCategory::Session,
            format!(
                "Skipping {}: session is not expired on-chain ({}s remaining)",
                short_id(session_hex),
                ends_at - now_secs()
            ),
            trace.clone(),
        )
        .await;
        return Err(CandidateOutcome::Failed(serde_json::json!({
            "sessionId": session_hex,
            "stakeMor": format!("{:.4}", stake_mor),
            "error": "Session is not expired on-chain",
        })));
    }

    Ok((chain_info, stake_mor))
}
