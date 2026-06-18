//! Error-path handling for a single reclaim close: phantom-closed detection,
//! nonce auto-reset, gas-exhaustion and provider-rights classification. Split
//! out of `reclaim_close.rs` to keep each file within the size budget.

use std::sync::Arc;

use crate::chain_writes::{ChainWriteKind, ChainWriteStore};
use crate::logs::{info_with_trace, warn_with_trace, LogCategory};
use crate::MorpheusClient;

use super::reclaim_close::CandidateOutcome;
use super::reclaim_helpers::{get_session_with_retries, short_id, ExpiredCandidate};

#[allow(clippy::too_many_arguments)]
pub(super) async fn handle_close_error(
    client: &Arc<MorpheusClient>,
    chain_writes: &Arc<ChainWriteStore>,
    candidate: &ExpiredCandidate,
    session_bytes: [u8; 32],
    stake_mor: f64,
    wallet_addr: &str,
    operation_id: &str,
    total_remaining: f64,
    e: crate::error::Error,
    trace: Option<String>,
) -> CandidateOutcome {
    let session_hex = &candidate.session_id;

    let actually_closed = match get_session_with_retries(client, session_bytes).await {
        Ok(info) => !info.closed_at.is_zero(),
        Err(_) => false,
    };

    if actually_closed {
        let _ = chain_writes.record(
            ChainWriteKind::CloseSingle,
            wallet_addr,
            Some(session_hex),
            "already_closed",
            Some(operation_id),
            Some(&serde_json::json!({
                "stakeMor": format!("{:.4}", stake_mor),
                "phantom": true,
            })),
        );
        info_with_trace(
            LogCategory::Session,
            format!(
                "Session {} already closed on-chain, blacklisting phantom",
                short_id(session_hex)
            ),
            trace.clone(),
        )
        .await;
        let mut pool = client.session_manager.pool_mut().await;
        pool.remove_expired(session_hex);
        pool.add_to_blacklist(session_hex);
        client.chain_session_cache.invalidate();
        return CandidateOutcome::Closed {
            entry: serde_json::json!({
                "sessionId": session_hex,
                "stakeMor": format!("{:.4}", stake_mor),
                "txHash": "already_closed",
            }),
            stake_mor,
        };
    }

    let err_str = e.to_string();
    client.auto_reset_nonce_on_error(&err_str).await;

    let is_gas_error = err_str.contains("insufficient funds for gas")
        || err_str.contains("insufficient funds for intrinsic transaction cost");
    if is_gas_error {
        warn_with_trace(
            LogCategory::Session,
            format!(
                "OUT OF GAS: Wallet needs ETH on Base to close sessions and reclaim {:.1} MOR. Send ETH to {} and restart.",
                total_remaining,
                wallet_addr
            ),
            trace.clone(),
        )
        .await;
        return CandidateOutcome::GasExhausted {
            entry: serde_json::json!({
                "sessionId": session_hex,
                "stakeMor": format!("{:.4}", stake_mor),
                "error": format!("Out of ETH for gas. Send ETH to {} on Base.", wallet_addr),
            }),
        };
    }

    let is_provider_rights = err_str.contains("provider_report_required")
        || err_str.contains("InsufficientRightsForOperation")
        || err_str.contains("2e980d14");

    if is_provider_rights {
        warn_with_trace(
            LogCategory::Session,
            format!(
                "Locked {}: contract requires provider-signed receipt",
                short_id(session_hex)
            ),
            trace.clone(),
        )
        .await;
        CandidateOutcome::Locked {
            entry: serde_json::json!({
                "sessionId": session_hex,
                "stakeMor": format!("{:.4}", stake_mor),
                "reason": "provider_report_rejected",
                "error": "Contract rejected close: provider-signed receipt required. MOR is locked until the provider cooperates.",
            }),
            stake_mor,
        }
    } else {
        info_with_trace(
            LogCategory::Session,
            format!(
                "ERROR: Failed to close session {} (still open on-chain): {}",
                short_id(session_hex),
                e
            ),
            trace.clone(),
        )
        .await;
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        CandidateOutcome::Failed(serde_json::json!({
            "sessionId": session_hex,
            "stakeMor": format!("{:.4}", stake_mor),
            "error": err_str,
        }))
    }
}
