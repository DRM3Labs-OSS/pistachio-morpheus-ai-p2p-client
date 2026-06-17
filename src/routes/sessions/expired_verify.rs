//! Direct-chain verification helpers for expired-session reconciliation.

use crate::{hex_to_bytes32, MorpheusClient};

#[allow(dead_code)]
pub(super) async fn verify_chain_claimables_against_chain(
    client: &MorpheusClient,
    chain: &crate::wallet::ChainWalletData,
    now_secs: u64,
) -> Option<crate::wallet::ChainWalletData> {
    if chain.claimable_session_list.is_empty() {
        return Some(chain.clone());
    }

    let mut verified = Vec::new();
    for row in &chain.claimable_session_list {
        let session_id = match hex_to_bytes32(&row.id) {
            Ok(id) => id,
            Err(_) => return None,
        };
        let info = match client.contracts.get_session_raw(session_id).await {
            Ok(info) => info,
            Err(e) => {
                tracing::warn!(
                    "Could not verify chain claimable session {} against chain: {}",
                    &row.id[..10.min(row.id.len())],
                    e
                );
                return None;
            }
        };
        if info.closed_at.is_zero() && info.ends_at <= alloy::primitives::U256::from(now_secs) {
            verified.push(row.clone());
        }
    }

    let claimable_f: f64 = verified
        .iter()
        .map(|s| s.stake.parse::<u128>().unwrap_or(0) as f64 / 1e18)
        .sum();
    let mut filtered = chain.clone();
    filtered.claimable_session_list = verified;
    filtered.claimable_sessions = filtered.claimable_session_list.len() as u64;
    filtered.claimable_f = claimable_f;
    filtered.claimable = format!("{:.4}", claimable_f);
    Some(filtered)
}

pub(super) async fn verify_local_expired_against_chain(
    client: &MorpheusClient,
    local_expired: &[crate::receipt_store::SessionReceipt],
    now_secs: u64,
) -> crate::wallet::SessionEnumeration {
    let mut claimable = Vec::new();

    for row in local_expired {
        let Some(session_id) = row.chain_session_id.as_deref() else {
            continue;
        };
        let Ok(session_bytes) = hex_to_bytes32(session_id) else {
            continue;
        };
        let Ok(info) = client.contracts.get_session_raw(session_bytes).await else {
            continue;
        };
        if info.closed_at.is_zero() && info.ends_at <= alloy::primitives::U256::from(now_secs) {
            claimable.push(crate::wallet::EnumeratedSession {
                id: session_bytes,
                stake: info.stake,
                model_id: info.model_id,
                bid_id: info.bid_id,
                ends_at: info.ends_at.try_into().unwrap_or(u64::MAX),
            });
        }
    }

    crate::wallet::SessionEnumeration {
        active: Vec::new(),
        claimable,
        partial: true,
    }
}
