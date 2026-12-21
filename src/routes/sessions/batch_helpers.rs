//! Approval collection + result-persistence loop for `batch_create_sessions`.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::Json;

use crate::{MorRpc, MorpheusClient};

pub(super) type StakeResult = (bool, Option<String>, Option<String>, u64);
type ErrResponse = (StatusCode, Json<serde_json::Value>);

/// Verify the wallet holds enough MOR for the whole batch, then ensure the
/// Diamond has a sufficient MOR allowance (approving MAX once per process).
pub(super) async fn check_balance_and_approve(
    signing_client: &Arc<crate::contracts::SigningContractClient>,
    total_stake: f64,
    total_wei: alloy::primitives::U256,
) -> Result<(), ErrResponse> {
    let balance = signing_client.get_mor_balance().await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("Balance check: {}", e)})),
        )
    })?;
    if balance < total_wei {
        let bal_mor = balance.to::<u128>() as f64 / 1e18;
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("Need {:.1} MOR, have {:.1}", total_stake, bal_mor)
            })),
        ));
    }

    use std::sync::atomic::{AtomicBool, Ordering};
    static BATCH_APPROVED: AtomicBool = AtomicBool::new(false);
    if !BATCH_APPROVED.load(Ordering::Relaxed) {
        let allowance = signing_client.get_mor_allowance().await.unwrap_or_default();
        if allowance < total_wei {
            match signing_client
                .approve_mor(alloy::primitives::U256::MAX)
                .await
            {
                Ok(_) => {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                }
                Err(e) => {
                    return Err((
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({"error": format!("MOR approval failed: {}", e)})),
                    ));
                }
            }
        }
        BATCH_APPROVED.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// A model whose provider approval succeeded, ready to open on-chain.
pub(super) struct StakeInput {
    pub model: String,
    pub stake: alloy::primitives::U256,
    pub approval: Vec<u8>,
    pub approval_sig: Vec<u8>,
}

/// Collect provider session approvals for every model (bounded concurrency),
/// splitting them into ready-to-stake inputs and per-model failure rows.
pub(super) async fn collect_approvals(
    client: &Arc<MorpheusClient>,
    mor_rpc: &MorRpc,
    models: &[String],
    stake_wei: alloy::primitives::U256,
) -> (Vec<StakeInput>, Vec<serde_json::Value>) {
    const MAX_CONCURRENT_APPROVALS: usize = 3;
    tracing::info!(
        "Batch: collecting provider approvals for {} models ({} concurrent)",
        models.len(),
        MAX_CONCURRENT_APPROVALS
    );

    let cap = super::create_helpers::max_lanes_per_provider();
    let mut lane_counts = super::create_helpers::active_lanes_by_provider(client).await;

    // Pre-assign bids sequentially against the per-provider cap so a 10-20 lane
    // batch automatically spills across providers instead of piling every lane
    // onto one host's concurrency ceiling.
    type PlannedBid = (String, Option<(String, String, String)>);
    let mut planned: Vec<PlannedBid> = Vec::with_capacity(models.len());
    for model in models {
        let bids = client.find_all_bids_from_cache(model).await;
        let live: Vec<_> = bids
            .into_iter()
            .filter(|(_, _, ep, _, _, _)| !crate::provider::is_provider_blocked(ep))
            .collect();
        let picked = super::create_helpers::pick_bid_under_provider_cap(
            &live,
            |(addr, _, _, _, _, _)| addr,
            &lane_counts,
            cap,
        );
        if let Some((addr, bid_id_str, endpoint, _, _, _)) = picked {
            *lane_counts.entry(addr.to_lowercase()).or_insert(0) += 1;
            planned.push((model.clone(), Some((addr, bid_id_str, endpoint))));
        } else {
            planned.push((model.clone(), None));
        }
    }

    let semaphore = Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_APPROVALS));
    let approval_futures: Vec<_> = planned
        .into_iter()
        .map(|(model, picked)| {
            let spend = stake_wei.to_string();
            let sem = Arc::clone(&semaphore);
            async move {
                let _permit = sem.acquire().await.unwrap();
                let (_addr, bid_id_str, endpoint) = match picked {
                    Some(b) => b,
                    None => {
                        let err = format!("No live bid for '{}'", model);
                        return (model, Err(err));
                    }
                };

                let bid_id_hex = format!(
                    "0x{}",
                    hex::encode(crate::hex_to_bytes32(&bid_id_str).unwrap_or_default())
                );

                match mor_rpc
                    .initiate_session(&endpoint, &bid_id_hex, &spend)
                    .await
                {
                    Ok((_, approval, sig)) => (model, Ok((approval, sig))),
                    Err(e) => (model, Err(format!("Provider: {}", e))),
                }
            }
        })
        .collect();

    let approval_results = futures::future::join_all(approval_futures).await;

    let mut inputs: Vec<StakeInput> = Vec::new();
    let mut failures: Vec<serde_json::Value> = Vec::new();
    for (model, result) in &approval_results {
        match result {
            Ok((approval, sig)) => {
                inputs.push(StakeInput {
                    model: model.clone(),
                    stake: stake_wei,
                    approval: approval.clone(),
                    approval_sig: sig.clone(),
                });
            }
            Err(err) => {
                failures.push(serde_json::json!({
                    "model": model,
                    "success": false,
                    "error": err,
                }));
            }
        }
    }

    (inputs, failures)
}
