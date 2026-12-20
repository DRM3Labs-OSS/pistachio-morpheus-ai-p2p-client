//! Helpers for the `create_session` handler: bid selection/verification,
//! session persistence, and post-stake finalization.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{hex_to_bytes32, MorpheusClient};
use axum::http::StatusCode;
use axum::Json;

/// Default per-provider concurrent lane cap when auto-selecting bids.
/// Live Base mainnet HWM testing (2026-12-18) confirmed frontier providers such
/// as `bartly.eth64.de` enforce an 8-stream backend ceiling (`502 no capacity`
/// on slots 9+). Spreading lanes across providers avoids hitting single-host
/// capacity walls while still preferring the cheapest provider first.
pub(super) const DEFAULT_MAX_LANES_PER_PROVIDER: usize = 8;

pub(super) fn max_lanes_per_provider() -> usize {
    std::env::var("PISTACHIO_MAX_LANES_PER_PROVIDER")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_MAX_LANES_PER_PROVIDER)
}

/// Count currently active (non-expired) sessions grouped by lowercase provider address.
pub(super) async fn active_lanes_by_provider(
    client: &Arc<MorpheusClient>,
) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let pool = client.session_manager.pool().await;
    for sessions in pool.sessions.values() {
        for s in sessions {
            if !s.is_expired() {
                *counts.entry(s.provider.to_lowercase()).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// Pick the best live bid whose provider currently holds fewer than `cap` lanes.
/// Falls back to the least-loaded provider when every live provider is at or
/// above `cap` so single-provider models never fail unnecessarily.
pub(super) fn pick_bid_under_provider_cap<T: Clone>(
    live_bids: &[T],
    provider_of: impl Fn(&T) -> &str,
    lane_counts: &HashMap<String, usize>,
    cap: usize,
) -> Option<T> {
    if live_bids.is_empty() {
        return None;
    }
    if let Some(under_cap) = live_bids.iter().find(|b| {
        let count = lane_counts
            .get(&provider_of(b).to_lowercase())
            .copied()
            .unwrap_or(0);
        count < cap
    }) {
        return Some(under_cap.clone());
    }
    live_bids
        .iter()
        .min_by_key(|b| {
            lane_counts
                .get(&provider_of(b).to_lowercase())
                .copied()
                .unwrap_or(0)
        })
        .cloned()
}

type ErrResponse = (StatusCode, Json<serde_json::Value>);

/// A live, on-chain-verified bid selected for a new session.
pub(super) struct SelectedBid {
    pub bid_id: [u8; 32],
    pub bid_id_str: String,
    pub endpoint: String,
    pub actual_model_name: String,
    pub actual_model_id: [u8; 32],
    pub price_per_second_u128: u128,
}

/// Find a live bid for `model` (honoring `preferred_provider`), confirm it is
/// still active on-chain, and parse the bid/model IDs.
pub(super) async fn select_and_verify_bid(
    client: &Arc<MorpheusClient>,
    model: &str,
    preferred_provider: &Option<String>,
) -> Result<SelectedBid, ErrResponse> {
    let all_bids = client.find_all_bids_from_cache(model).await;
    let live_bids: Vec<_> = all_bids
        .into_iter()
        .filter(|(_, _, endpoint, _, _, _)| !crate::provider::is_provider_blocked(endpoint))
        .collect();

    if live_bids.is_empty() {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": format!("No live provider for model '{}'. All providers are offline or blocked.", model)
            })),
        ));
    }

    tracing::info!(
        "Found {} live bids for '{}' (blocked providers filtered out)",
        live_bids.len(),
        model
    );

    let selected_bid = if let Some(ref pref) = preferred_provider {
        let pref_lower = pref.to_lowercase();
        live_bids
            .iter()
            .find(|(addr, _, _, _, _, _)| addr.to_lowercase() == pref_lower)
            .cloned()
            .or_else(|| {
                tracing::warn!(
                    "Preferred provider {} not found for '{}', falling back to any live bid",
                    pref,
                    model
                );
                live_bids.first().cloned()
            })
    } else {
        let lane_counts = active_lanes_by_provider(client).await;
        let cap = max_lanes_per_provider();
        pick_bid_under_provider_cap(&live_bids, |(addr, _, _, _, _, _)| addr, &lane_counts, cap)
    };

    let (
        _provider_address_str,
        bid_id_str,
        endpoint,
        actual_model_name,
        actual_model_id_str,
        price_per_second_u128,
    ) = selected_bid.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": format!("No live bids for '{}' after filtering blocked providers.", model)
            })),
        )
    })?;

    let bid_id_pre = hex_to_bytes32(&bid_id_str).ok();
    if let Some(bid_bytes) = bid_id_pre {
        match client.contracts.is_bid_active(bid_bytes).await {
            Ok(false) => {
                tracing::warn!(
                    "Pre-flight: bid {} is deleted on-chain, quarantining",
                    &bid_id_str[..16.min(bid_id_str.len())]
                );
                client.quarantine_bid(&bid_id_str).await;
                let _ = client.marketplace.load().await;
                return Err((
                    StatusCode::GONE,
                    Json(serde_json::json!({
                        "error": format!(
                            "This model isn't available right now. The provider removed '{}'. Try a different model.",
                            actual_model_name
                        )
                    })),
                ));
            }
            Ok(true) => {
                tracing::debug!(
                    "Pre-flight: bid {} confirmed active on-chain",
                    &bid_id_str[..16.min(bid_id_str.len())]
                );
            }
            Err(e) => {
                tracing::debug!("Pre-flight bid check failed (non-fatal): {}", e);
            }
        }
    }

    let bid_id = hex_to_bytes32(&bid_id_str).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("Invalid bid ID: {}", e)})),
        )
    })?;
    let actual_model_id = hex_to_bytes32(&actual_model_id_str).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("Invalid model ID: {}", e)})),
        )
    })?;

    Ok(SelectedBid {
        bid_id,
        bid_id_str,
        endpoint,
        actual_model_name,
        actual_model_id,
        price_per_second_u128,
    })
}

#[cfg(test)]
mod tests {
    use super::pick_bid_under_provider_cap;
    use std::collections::HashMap;

    #[test]
    fn spills_to_second_provider_after_hitting_cap() {
        let bids = vec![("0xBARTLY", "bid-1"), ("0xSECOND", "bid-2")];
        let mut counts = HashMap::new();

        // First 8 lanes go to cheapest provider
        for _ in 0..8 {
            let picked = pick_bid_under_provider_cap(&bids, |b| b.0, &counts, 8).unwrap();
            assert_eq!(picked.0, "0xBARTLY");
            *counts.entry(picked.0.to_lowercase()).or_insert(0) += 1;
        }

        // 9th lane spills to second provider
        let ninth = pick_bid_under_provider_cap(&bids, |b| b.0, &counts, 8).unwrap();
        assert_eq!(ninth.0, "0xSECOND");
    }

    #[test]
    fn falls_back_to_least_loaded_when_all_providers_at_cap() {
        let bids = vec![("0xA", "bid-a"), ("0xB", "bid-b")];
        let mut counts = HashMap::new();
        counts.insert("0xa".to_string(), 10);
        counts.insert("0xb".to_string(), 8);

        let picked = pick_bid_under_provider_cap(&bids, |b| b.0, &counts, 8).unwrap();
        assert_eq!(picked.0, "0xB");
    }

    #[test]
    fn single_provider_still_works_above_cap() {
        let bids = vec![("0xONLY", "bid-only")];
        let mut counts = HashMap::new();
        counts.insert("0xonly".to_string(), 9);

        let picked = pick_bid_under_provider_cap(&bids, |b| b.0, &counts, 8).unwrap();
        assert_eq!(picked.0, "0xONLY");
    }
}
