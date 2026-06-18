//! Row-emission + stake-math helpers for `reconcile_expired`.

use std::collections::{HashMap, HashSet};

use crate::wallet::{ChainWalletData, SessionEnumeration};

/// Format a U256 stake (wei) as a 4-decimal MOR string.
pub(super) fn stake_wei_to_mor_string(stake: alloy::primitives::U256) -> String {
    let mor = stake.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
    format!("{:.4}", mor)
}

/// Same conversion but as an f64 so totals can sum without repeated parsing.
pub(super) fn stake_wei_to_mor_f64(stake: alloy::primitives::U256) -> f64 {
    stake.to_string().parse::<f64>().unwrap_or(0.0) / 1e18
}

pub(super) fn emitted_stake_mor(rows: &[serde_json::Value]) -> f64 {
    rows.iter()
        .filter_map(|row| row.get("stakeMor").and_then(|v| v.as_str()))
        .filter_map(|stake| stake.parse::<f64>().ok())
        .sum()
}

/// Behavior 3: chain merge with phantom filter. Appends chain claimable rows to
/// `out` and returns the set of chain session ids it emitted.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_chain_merge_rows(
    out: &mut Vec<serde_json::Value>,
    chain: &ChainWalletData,
    emitted_local_ids: &HashSet<String>,
    chain_claimable_ids: &Option<HashSet<String>>,
    bid_names: &HashMap<String, String>,
    resolve_model: &dyn Fn(&str) -> String,
    now_i: i64,
) -> HashSet<String> {
    let mut emitted_from_chain: HashSet<String> = HashSet::new();
    for s in chain.claimable_session_list.iter() {
        let sid_lc = s.id.to_lowercase();
        if emitted_local_ids.contains(&sid_lc) {
            continue;
        }
        // Phantom filter fires only on authoritative chain_view. On
        // partial or chain-absent, chain passes through unchanged.
        if let Some(ref chain_set) = chain_claimable_ids {
            if !chain_set.contains(&sid_lc) {
                continue;
            }
        }
        let display_name = if !s.model_name.is_empty() {
            s.model_name.clone()
        } else {
            let resolved = resolve_model(&s.model_id);
            if resolved.starts_with("0x") && resolved.len() > 20 {
                bid_names
                    .get(&s.model_id)
                    .cloned()
                    .unwrap_or_else(|| "Unknown".to_string())
            } else {
                resolved
            }
        };
        let expired_ago = (now_i - s.ends_at as i64).max(0);
        let hours_ago = (expired_ago / 3600) as u64;
        out.push(serde_json::json!({
            "sessionId": s.id,
            "modelId": s.model_id,
            "modelName": display_name,
            "modelUnknown": display_name == "Unknown",
            "stakeMor": s.stake_mor,
            "expiredHoursAgo": hours_ago,
            "source": "chain",
        }));
        emitted_from_chain.insert(sid_lc);
    }
    emitted_from_chain
}

/// Behavior 4: chain-only emission. Appends rows from the chain enumeration that
/// were not already emitted from local receipts or the chain claimable list.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_chain_only_rows(
    out: &mut Vec<serde_json::Value>,
    chain_rows: &SessionEnumeration,
    emitted_local_ids: &HashSet<String>,
    emitted_from_chain: &HashSet<String>,
    bid_names: &HashMap<String, String>,
    resolve_model: &dyn Fn(&str) -> String,
    resolve_session_meta: &dyn Fn(&str) -> Option<String>,
    now_i: i64,
) {
    for entry in chain_rows.claimable.iter() {
        let sid_lc = format!("0x{}", hex::encode(entry.id)).to_lowercase();
        if emitted_local_ids.contains(&sid_lc) || emitted_from_chain.contains(&sid_lc) {
            continue;
        }
        let model_id_hex = format!("0x{}", hex::encode(entry.model_id));
        let bid_id_hex = format!("0x{}", hex::encode(entry.bid_id));
        let has_model = entry.model_id != [0u8; 32];
        let has_bid = entry.bid_id != [0u8; 32];
        let display_name = if has_model {
            let resolved = resolve_model(&model_id_hex);
            if resolved.starts_with("0x") && resolved.len() > 20 {
                bid_names
                    .get(&model_id_hex)
                    .or_else(|| bid_names.get(&bid_id_hex))
                    .cloned()
                    .or_else(|| resolve_session_meta(&sid_lc))
                    .unwrap_or_else(|| "Unknown".to_string())
            } else {
                resolved
            }
        } else if has_bid {
            bid_names
                .get(&bid_id_hex)
                .cloned()
                .or_else(|| resolve_session_meta(&sid_lc))
                .unwrap_or_else(|| "Unknown".to_string())
        } else {
            resolve_session_meta(&sid_lc).unwrap_or_else(|| "Unknown".to_string())
        };
        let hours_ago = if entry.ends_at > 0 {
            ((now_i - entry.ends_at as i64).max(0) / 3600) as u64
        } else {
            0_u64
        };
        out.push(serde_json::json!({
            "sessionId": sid_lc,
            "modelId": if has_model { model_id_hex } else { String::new() },
            "modelName": display_name,
            "modelUnknown": display_name == "Unknown",
            "stakeMor": stake_wei_to_mor_string(entry.stake),
            "expiredHoursAgo": hours_ago,
            "source": "chain_only",
        }));
    }
}
