//! Helpers for the `create_session` handler: bid selection/verification,
//! session persistence, and post-stake finalization.

use std::sync::Arc;

use crate::{hex_to_bytes32, MorpheusClient};
use axum::http::StatusCode;
use axum::Json;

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
                live_bids.into_iter().next()
            })
    } else {
        live_bids.into_iter().next()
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
