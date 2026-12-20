use std::sync::Arc;

use crate::chain_writes::ChainWriteStore;
use crate::logs::{info_with_trace, warn_with_trace, LogCategory};
use crate::operations::{OperationKind, OperationRegistry};
use crate::MorpheusClient;

use super::reclaim_close::{close_one_candidate, CandidateOutcome};
pub(crate) use super::reclaim_helpers::{authoritative_snapshot, ReclaimOutcome};
use super::reclaim_helpers::{gather_expired, CHAIN_SETTLE_MAX_SECS, RECLAIM_DEADLINE_SECS};

pub async fn run_reclaim(
    client: Arc<MorpheusClient>,
    registry: OperationRegistry,
    chain_writes: Arc<ChainWriteStore>,
    operation_id: String,
) {
    let trace = Some(operation_id.clone());
    let _refresh_guard = client.session_manager.refresh_pause_guard();

    let wallet_addr = match client.config.wallet_address.as_deref() {
        Some(a) if !a.is_empty() => a.to_string(),
        _ => {
            registry.fail(&operation_id, "no wallet configured").await;
            return;
        }
    };

    let expired_ids = gather_expired(&client).await;
    let total = expired_ids.len() as u32;
    registry
        .update(&operation_id, |op| op.progress.total = total)
        .await;

    if expired_ids.is_empty() {
        info_with_trace(
            LogCategory::Session,
            "Reclaim: nothing to close",
            trace.clone(),
        )
        .await;
        let snapshot = authoritative_snapshot(&client, &wallet_addr).await;
        registry
            .complete(
                &operation_id,
                serde_json::json!({
                    "success": true,
                    "closed": [],
                    "closedCount": 0,
                    "failed": [],
                    "failedCount": 0,
                    "totalReclaimedMor": "0.0000",
                    "fundingPoolIssue": false,
                    "message": "No expired sessions to reclaim.",
                    "authoritativeState": snapshot,
                }),
            )
            .await;
        return;
    }

    info_with_trace(
        LogCategory::Session,
        format!("Reclaim: {} expired sessions queued", expired_ids.len()),
        trace.clone(),
    )
    .await;

    let signing_client = {
        let write_rpc = crate::rpc::next_write_rpc();
        let fresh = match client.config.private_key.as_deref() {
            Some(pk) if !pk.is_empty() => crate::contracts::SigningContractClient::new(
                &write_rpc,
                pk,
                &client.config.diamond_address,
                &client.config.mor_token_address,
            )
            .await
            .ok()
            .map(Arc::new),
            _ => None,
        };
        match fresh {
            Some(c) => c,
            None => match client.get_signing_client().await {
                Some(c) => c,
                None => {
                    registry
                        .fail(&operation_id, "No signing client".to_string())
                        .await;
                    return;
                }
            },
        }
    };

    let mut outcome = ReclaimOutcome::empty();
    let total_expired: f64 = expired_ids.iter().map(|c| c.stake_mor).sum();
    outcome.set_total_expired_stake(total_expired);
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(RECLAIM_DEADLINE_SECS);

    let prefetched = super::reclaim_helpers::prefetch_provider_reports(
        &client,
        &signing_client,
        &expired_ids,
        trace.clone(),
    )
    .await;

    for (idx, candidate) in expired_ids.iter().enumerate() {
        if std::time::Instant::now() >= deadline {
            let remaining: Vec<_> = expired_ids[idx..]
                .iter()
                .map(|c| {
                    outcome.total_locked += c.stake_mor;
                    serde_json::json!({
                        "sessionId": c.session_id,
                        "stakeMor": format!("{:.4}", c.stake_mor),
                        "error": "Skipped: operation deadline reached",
                    })
                })
                .collect();
            outcome.locked.extend(remaining);
            outcome.deadline_hit = true;
            warn_with_trace(
                LogCategory::Session,
                format!(
                    "Reclaim deadline ({}s): {} sessions skipped",
                    RECLAIM_DEADLINE_SECS,
                    expired_ids.len() - idx
                ),
                trace.clone(),
            )
            .await;
            break;
        }

        registry
            .update(&operation_id, |op| op.progress.current = idx as u32)
            .await;

        let result = close_one_candidate(
            &client,
            &signing_client,
            candidate,
            &prefetched,
            &chain_writes,
            &wallet_addr,
            &operation_id,
            outcome.total_remaining(),
            trace.clone(),
        )
        .await;

        match result {
            CandidateOutcome::Closed { entry, stake_mor } => {
                outcome.total_reclaimed += stake_mor;
                outcome.closed.push(entry);
            }
            CandidateOutcome::Failed(entry) => outcome.failed.push(entry),
            CandidateOutcome::Locked { entry, stake_mor } => {
                outcome.total_locked += stake_mor;
                outcome.locked.push(entry);
            }
            CandidateOutcome::StaleChainRow(entry) => outcome.stale_chain_rows.push(entry),
            CandidateOutcome::GasExhausted { entry } => {
                outcome.gas_exhausted = true;
                outcome.failed.push(entry);
                break;
            }
        }
    }

    registry
        .update(&operation_id, |op| op.progress.current = total)
        .await;

    outcome.funding_pool_issue = outcome.failed.iter().any(|f| {
        f["error"]
            .as_str()
            .unwrap_or("")
            .contains("funding_pool_drained")
    });

    info_with_trace(
        LogCategory::Session,
        "Reclaim: waiting for chain to re-index closed sessions",
        trace.clone(),
    )
    .await;
    let _ = client
        .chain_session_cache
        .refresh(std::time::Duration::from_secs(CHAIN_SETTLE_MAX_SECS))
        .await;

    let snapshot = authoritative_snapshot(&client, &wallet_addr).await;

    let first_error = outcome
        .failed
        .first()
        .and_then(|f| f["error"].as_str())
        .unwrap_or("Unknown blockchain error");

    let msg = if outcome.gas_exhausted {
        format!(
            "OUT OF GAS: Wallet needs ETH on Base to reclaim {:.1} MOR in expired sessions. Send ETH to {}",
            outcome.total_remaining(),
            wallet_addr
        )
    } else if outcome.funding_pool_issue {
        "Session closes failing, Morpheus funding pool may be drained. MOR is safe but locked. Network-wide issue.".to_string()
    } else if outcome.closed.is_empty() && !outcome.failed.is_empty() {
        format!(
            "Reclaim failed for {} session(s): {}",
            outcome.failed.len(),
            first_error
        )
    } else if !outcome.failed.is_empty() {
        format!(
            "Closed {} session(s) ({:.4} MOR), but {} failed: {}",
            outcome.closed.len(),
            outcome.total_reclaimed,
            outcome.failed.len(),
            first_error
        )
    } else {
        format!(
            "Closed {} sessions, reclaimed {:.4} MOR",
            outcome.closed.len(),
            outcome.total_reclaimed
        )
    };

    if outcome.closed.is_empty() && !outcome.failed.is_empty() {
        warn_with_trace(LogCategory::Session, msg.clone(), trace.clone()).await;
        registry.fail(&operation_id, msg).await;
        drop(_refresh_guard);
        let _ = (OperationKind::Reclaim, registry);
        return;
    }

    info_with_trace(LogCategory::Session, msg.clone(), trace.clone()).await;

    registry
        .complete(
            &operation_id,
            serde_json::json!({
                "success": outcome.failed.is_empty(),
                "closed": outcome.closed,
                "closedCount": outcome.closed.len(),
                "failed": outcome.failed,
                "failedCount": outcome.failed.len(),
                "locked": outcome.locked,
                "lockedCount": outcome.locked.len(),
                "stalechainRows": outcome.stale_chain_rows,
                "stalechainRowCount": outcome.stale_chain_rows.len(),
                "totalReclaimedMor": format!("{:.4}", outcome.total_reclaimed),
                "totalLockedMor": format!("{:.4}", outcome.total_locked),
                "deadlineHit": outcome.deadline_hit,
                "gasExhausted": outcome.gas_exhausted,
                "fundingPoolIssue": outcome.funding_pool_issue,
                "message": msg,
                "authoritativeState": snapshot,
            }),
        )
        .await;

    drop(_refresh_guard);

    let _ = (OperationKind::Reclaim, registry);
}
