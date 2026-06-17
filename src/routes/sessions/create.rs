use std::str::FromStr;
use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};

use super::create_helpers::select_and_verify_bid;
use super::create_persist::{finalize_session, persist_opened_session, PersistContext};
use crate::routes::helpers::require_wallet;

pub async fn create_session(
    State(client): State<Arc<MorpheusClient>>,
    Extension(chain_writes): Extension<Arc<crate::chain_writes::ChainWriteStore>>,
    Extension(receipts): Extension<Arc<crate::receipt_store::ReceiptStore>>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    tracing::info!("POST /api/sessions: handler entered");
    require_wallet(&client)?;

    use crate::MorRpc;

    let model = body["model"]
        .as_str()
        .unwrap_or("llama-3.3-70b")
        .to_string();
    let preferred_provider = body["provider"].as_str().map(|s| s.to_string());
    tracing::info!(
        "create_session: model={}, provider={:?}, starting pre-checks",
        model,
        preferred_provider
    );
    let stake_mor: f64 = body["stake"].as_f64().unwrap_or(0.01);

    if stake_mor <= 0.0 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "stake must be positive"})),
        ));
    }

    let wallet = match client.config.wallet_address.as_deref() {
        Some(w) if !w.is_empty() && w != "0x0000000000000000000000000000000000000000" => w,
        _ => {
            return Err((
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({
                    "error": {
                        "message": "Staking wallet required. Set your staking wallet private key: pistachio config set private-key",
                        "type": "wallet_required"
                    }
                })),
            ));
        }
    };

    let stake_wei = alloy::primitives::U256::from((stake_mor * 1e18) as u128);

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

    super::approval::check_balances(&client, wallet, stake_mor).await?;

    let bid = select_and_verify_bid(&client, &model, &preferred_provider).await?;

    let stipend_factor = 0.00315_f64;
    let estimated_duration_secs = if bid.price_per_second_u128 > 0 {
        ((stake_mor * stipend_factor * 1e18) / bid.price_per_second_u128 as f64) as u64
    } else {
        604800u64
    };
    let estimated_minutes = estimated_duration_secs / 60;

    tracing::info!(
        "Session estimate for {:.4} MOR on '{}': ~{} minutes (~{:.1} hours) at {:.6} MOR/day",
        stake_mor,
        model,
        estimated_minutes,
        estimated_minutes as f64 / 60.0,
        (bid.price_per_second_u128 as f64 * 86400.0) / 1e18
    );

    if estimated_minutes < 5 {
        tracing::warn!(
            "Short session: {} MOR on '{}' will only last ~{} minutes",
            stake_mor,
            model,
            estimated_minutes
        );
    }

    super::approval::ensure_mor_approval(&signing_client, stake_wei).await?;

    let mor_rpc = match MorRpc::new(client.config.private_key.as_deref().unwrap_or("")) {
        Ok(m) => m,
        Err(e) => {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, {
                tracing::error!("MOR RPC client error: {}", e);
                Json(
                    serde_json::json!({"error": "Failed to initialize provider communication. Check wallet configuration."}),
                )
            }));
        }
    };

    let bid_id_hex = format!("0x{}", hex::encode(bid.bid_id));
    let spend = stake_wei.to_string();

    let (actual_provider_addr, approval, approval_sig) = match tokio::time::timeout(
        std::time::Duration::from_secs(30),
        mor_rpc.initiate_session(&bid.endpoint, &bid_id_hex, &spend),
    )
    .await
    {
        Ok(Ok(result)) => result,
        Ok(Err(e)) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": format!("Provider rejected session: {}", e)})),
            ));
        }
        Err(_) => {
            return Err((
                StatusCode::GATEWAY_TIMEOUT,
                Json(
                    serde_json::json!({"error": format!("Provider at {} did not respond in 30s", bid.endpoint)}),
                ),
            ));
        }
    };

    let actual_provider = match alloy::primitives::Address::from_str(&actual_provider_addr) {
        Ok(a) => a,
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": format!("Invalid provider address: {}", e)})),
            ));
        }
    };

    super::create_persist::spawn_ack_telemetry(wallet, &model, stake_mor);

    let stake_t0 = std::time::Instant::now();
    let _chain_guard = client.chain_write_lock.lock().await;
    let session_id = match tokio::time::timeout(
        std::time::Duration::from_secs(60),
        signing_client.open_session_with_approval(stake_wei, approval, approval_sig),
    )
    .await
    {
        Err(_) => {
            tracing::error!("openSession tx timed out after 60s");
            return Err((
                StatusCode::GATEWAY_TIMEOUT,
                Json(
                    serde_json::json!({"error": "On-chain transaction timed out after 60s. RPC may be overloaded."}),
                ),
            ));
        }
        Ok(Ok(id)) => {
            let _ = chain_writes.record(
                crate::chain_writes::ChainWriteKind::StakeSession,
                wallet,
                None,
                &id,
                None,
                Some(&serde_json::json!({
                    "model": &model,
                    "stakeMor": stake_mor,
                })),
            );
            client.chain_session_cache.invalidate();
            let cc = client.chain_session_cache.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                let _ = cc.refresh(std::time::Duration::from_secs(10)).await;
            });
            id
        }
        Ok(Err(e)) => {
            let error_str = e.to_string();
            tracing::error!(
                "Session creation failed: {}",
                &error_str[..error_str.len().min(200)]
            );
            client.auto_reset_nonce_on_error(&error_str).await;
            let user_message =
                super::approval::classify_session_error(&error_str, &client, &bid.bid_id_str).await;
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": user_message})),
            ));
        }
    };

    let model_id_hex = format!("0x{}", hex::encode(bid.actual_model_id)).to_lowercase();
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let ends_at = now_secs + estimated_duration_secs;

    let ctx = PersistContext {
        client: &client,
        receipts: &receipts,
        session_id: &session_id,
        actual_provider: &actual_provider,
        bid_id_str: &bid.bid_id_str,
        endpoint: &bid.endpoint,
        model: &model,
        actual_model_name: &bid.actual_model_name,
        model_id_hex: &model_id_hex,
        now_secs,
        ends_at,
        price_per_second_u128: bid.price_per_second_u128,
        stake_wei,
        stake_mor,
        stake_t0,
    };
    persist_opened_session(&ctx).await;
    finalize_session(&ctx, wallet).await;

    Ok(Json(serde_json::json!({
        "success": true,
        "txHash": session_id,
        "model": bid.actual_model_name,
        "actualModel": bid.actual_model_name,
        "requestedModel": model,
        "stake": stake_mor,
        "provider": actual_provider.to_string().to_lowercase(),
    })))
}
