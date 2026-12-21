//! Per-candidate close logic for `run_reclaim`. Each call verifies the session
//! on-chain, attempts the close with a (possibly prefetched) provider report,
//! and reports the outcome back to the loop, which accumulates it into the
//! `ReclaimOutcome`. Split out of `reclaim.rs` to keep that file under budget.

use std::collections::HashMap;
use std::sync::Arc;

use crate::chain_writes::{ChainWriteKind, ChainWriteStore};
use crate::logs::{info_with_trace, warn_with_trace, LogCategory};
use crate::MorpheusClient;

use super::reclaim_close_error::handle_close_error;
use super::reclaim_helpers::{parse_session_bytes, short_id, ExpiredCandidate};
use super::reclaim_verify::verify_chain_state;

/// What happened to a single candidate. The caller folds this into the running
/// `ReclaimOutcome`. `Closed` carries the reclaimed stake; `GasExhausted` tells
/// the loop to stop.
pub(super) enum CandidateOutcome {
    Closed {
        entry: serde_json::Value,
        stake_mor: f64,
    },
    Failed(serde_json::Value),
    Locked {
        entry: serde_json::Value,
        stake_mor: f64,
    },
    StaleChainRow(serde_json::Value),
    GasExhausted {
        entry: serde_json::Value,
    },
}

type PrefetchedReports = HashMap<String, Option<(Vec<u8>, Vec<u8>)>>;

#[allow(clippy::too_many_arguments)]
pub(super) async fn close_one_candidate(
    client: &Arc<MorpheusClient>,
    signing_client: &Arc<crate::contracts::SigningContractClient>,
    candidate: &ExpiredCandidate,
    prefetched: &PrefetchedReports,
    chain_writes: &Arc<ChainWriteStore>,
    wallet_addr: &str,
    operation_id: &str,
    total_remaining: f64,
    trace: Option<String>,
) -> CandidateOutcome {
    let session_hex = &candidate.session_id;
    let stake_mor = candidate.stake_mor;

    let session_bytes = match parse_session_bytes(session_hex) {
        Some(b) => b,
        None => {
            warn_with_trace(
                LogCategory::Session,
                format!("Reclaim: bad session id {}", session_hex),
                trace.clone(),
            )
            .await;
            return CandidateOutcome::Failed(serde_json::json!({
                "sessionId": session_hex,
                "stakeMor": format!("{:.4}", stake_mor),
                "error": "Invalid session ID format",
            }));
        }
    };

    info_with_trace(
        LogCategory::Session,
        format!(
            "Closing expired session {} ({:.4} MOR)",
            short_id(session_hex),
            stake_mor
        ),
        trace.clone(),
    )
    .await;

    let (chain_info, stake_mor) =
        match verify_chain_state(client, candidate, session_bytes, stake_mor, &trace).await {
            Ok((info, reconciled_stake)) => (info, reconciled_stake),
            Err(outcome) => return outcome,
        };

    let provider_report = prefetched.get(session_hex).and_then(|r| r.clone());
    let has_provider_report = provider_report.is_some();
    if !has_provider_report {
        info_with_trace(
            LogCategory::Session,
            format!(
                "No provider report for {}; closing with user-signed receipt",
                short_id(session_hex)
            ),
            trace.clone(),
        )
        .await;
    }

    let close_result = tokio::time::timeout(std::time::Duration::from_secs(180), async {
        let _write_guard = client.chain_write_lock.lock().await;
        signing_client
            .close_expired_session(session_bytes, provider_report)
            .await
    })
    .await;
    if close_result.is_err() {
        warn_with_trace(
            LogCategory::Session,
            format!(
                "Close tx for {} timed out after 180s, skipping",
                short_id(session_hex),
            ),
            trace.clone(),
        )
        .await;
        return CandidateOutcome::Failed(serde_json::json!({
            "sessionId": session_hex,
            "stakeMor": format!("{:.4}", stake_mor),
            "error": "Close tx timed out after 180s",
        }));
    }
    match close_result.unwrap() {
        Ok(tx_hash) => {
            if let Some(ref info) = chain_info {
                crate::provider_reputation::record_close_report(
                    &info.provider.to_string(),
                    has_provider_report,
                );
            }
            let _ = chain_writes.record(
                ChainWriteKind::CloseSingle,
                wallet_addr,
                Some(session_hex),
                &tx_hash,
                Some(operation_id),
                Some(&serde_json::json!({ "stakeMor": format!("{:.4}", stake_mor) })),
            );
            {
                let mut pool = client.session_manager.pool_mut().await;
                pool.remove_expired(session_hex);
                pool.add_to_blacklist(session_hex);
            }
            info_with_trace(
                LogCategory::Session,
                format!(
                    "Closed {} {:.4} MOR tx={}",
                    short_id(session_hex),
                    stake_mor,
                    short_id(&tx_hash)
                ),
                trace.clone(),
            )
            .await;
            if let Some(ref telem) = client.telemetry {
                let mut evt = crate::telemetry_store::TelemetryEvent::session_close(session_hex);
                evt.model = candidate.model_name.clone();
                evt.tx_hash = Some(tx_hash.clone());
                telem.record(&evt);
            }
            client.chain_session_cache.invalidate();
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            CandidateOutcome::Closed {
                entry: serde_json::json!({
                    "sessionId": session_hex,
                    "stakeMor": format!("{:.4}", stake_mor),
                    "txHash": tx_hash,
                }),
                stake_mor,
            }
        }
        Err(e) => {
            handle_close_error(
                client,
                chain_writes,
                candidate,
                session_bytes,
                stake_mor,
                wallet_addr,
                operation_id,
                total_remaining,
                e,
                trace,
            )
            .await
        }
    }
}
