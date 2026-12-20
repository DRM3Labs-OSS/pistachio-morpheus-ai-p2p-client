use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};

use crate::routes::helpers::require_wallet;

pub async fn batch_create_sessions(
    State(client): State<Arc<MorpheusClient>>,
    Extension(chain_writes): Extension<Arc<crate::chain_writes::ChainWriteStore>>,
    Extension(receipts): Extension<Arc<crate::receipt_store::ReceiptStore>>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    require_wallet(&client)?;

    use crate::MorRpc;

    let models: Vec<String> = body["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let stake_mor: f64 = body["stake"].as_f64().unwrap_or(5.0);
    let concurrent: bool = body["concurrent"].as_bool().unwrap_or(true);

    if models.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "models array is required"})),
        ));
    }
    if stake_mor < 5.0 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "minimum stake is 5 MOR per model"})),
        ));
    }

    let stake_wei = alloy::primitives::U256::from((stake_mor * 1e18) as u128);
    let total_stake = stake_mor * models.len() as f64;

    let signing_client = match client.get_signing_client().await {
        Some(sc) => sc,
        None => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(
                    serde_json::json!({"error": "No signing client. Check wallet and RPC config."}),
                ),
            ));
        }
    };

    let total_wei = alloy::primitives::U256::from((total_stake * 1e18) as u128);
    super::batch_helpers::check_balance_and_approve(&signing_client, total_stake, total_wei)
        .await?;

    let mor_rpc = MorRpc::new(client.config.private_key.as_deref().unwrap_or("")).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("MOR RPC: {}", e)})),
        )
    })?;

    let (inputs, failures) =
        super::batch_helpers::collect_approvals(&client, &mor_rpc, &models, stake_wei).await;

    if inputs.is_empty() {
        return Ok(Json(serde_json::json!({
            "txHash": null,
            "results": failures,
            "success": false,
            "error": "All provider approvals failed",
        })));
    }

    let _chain_guard = client.chain_write_lock.lock().await;

    if let Err(e) = client.reset_signing_client().await {
        tracing::warn!("Pre-flight nonce reset failed: {}", e);
    }

    tracing::info!(
        "Batch: firing {} openSession txs (concurrent={})",
        inputs.len(),
        concurrent
    );
    let batch_start = std::time::Instant::now();

    let signing_client = match client.get_signing_client().await {
        Some(sc) => sc,
        None => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "No signing client"})),
            ));
        }
    };

    let stake_one = |sc: Arc<crate::contracts::SigningContractClient>,
                     approval: Vec<u8>,
                     sig: Vec<u8>,
                     stake: alloy::primitives::U256| async move {
        let start = std::time::Instant::now();
        // Outer guard must exceed the on-chain receipt wait (TX_RECEIPT_TIMEOUT,
        // 120s); a 60s cap reports a tx whose receipt lands between 60s and 120s
        // as FAILED while it is still live in the mempool, and the next pass
        // re-stakes it — duplicating the stake. Let the inner receipt wait win.
        let stake_timeout =
            crate::contracts::abi::TX_RECEIPT_TIMEOUT + std::time::Duration::from_secs(10);
        let result = tokio::time::timeout(
            stake_timeout,
            sc.open_session_with_approval(stake, approval, sig),
        )
        .await;
        let elapsed = start.elapsed().as_millis() as u64;
        match result {
            Ok(Ok(session_id)) => (true, Some(session_id), None, elapsed),
            Ok(Err(e)) => (false, None, Some(e.to_string()), elapsed),
            Err(_) => (
                false,
                None,
                Some(format!("Tx timed out after {}s", stake_timeout.as_secs())),
                elapsed,
            ),
        }
    };

    let stake_results: Vec<(bool, Option<String>, Option<String>, u64)> = if concurrent {
        let futures: Vec<_> = inputs
            .iter()
            .map(|input| {
                stake_one(
                    Arc::clone(&signing_client),
                    input.approval.clone(),
                    input.approval_sig.clone(),
                    input.stake,
                )
            })
            .collect();
        futures::future::join_all(futures).await
    } else {
        let mut results = Vec::new();
        for input in &inputs {
            let r = stake_one(
                Arc::clone(&signing_client),
                input.approval.clone(),
                input.approval_sig.clone(),
                input.stake,
            )
            .await;
            results.push(r);
        }
        results
    };
    let batch_elapsed = batch_start.elapsed().as_millis() as u64;

    if stake_results.iter().any(|(ok, _, _, _)| !ok) {
        if let Err(e) = client.reset_signing_client().await {
            tracing::warn!("Post-batch nonce reset failed: {}", e);
        }
    }

    drop(_chain_guard);

    client.chain_session_cache.invalidate();
    let cc = client.chain_session_cache.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let _ = cc.refresh(std::time::Duration::from_secs(10)).await;
    });

    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let models: Vec<String> = inputs.iter().map(|i| i.model.clone()).collect();
    let (mut all_results, staked_count, failed_count) =
        super::batch_persist::persist_batch_results(
            &client,
            &chain_writes,
            &receipts,
            &models,
            stake_results,
            stake_wei,
            stake_mor,
            now_secs,
        )
        .await;
    all_results.extend(failures);

    {
        let pool = client.session_manager.pool().await;
        client.lanes.update_from_pool(&pool).await;
    }
    {
        let marketplace_data = client.marketplace.get().await;
        for p in &marketplace_data.providers {
            if !p.endpoint.is_empty() {
                client
                    .provider_client
                    .set_endpoint(&p.address, &p.endpoint)
                    .await;
            }
        }
    }
    tracing::info!(
        "Batch: {} staked, {} failed in {}ms",
        staked_count,
        failed_count,
        batch_elapsed
    );

    let client_bg = client.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        let _ = client_bg.refresh_sessions().await;
    });

    Ok(Json(serde_json::json!({
        "results": all_results,
        "success": staked_count > 0,
        "staked": staked_count,
        "failed": failed_count,
        "totalMs": batch_elapsed,
    })))
}
