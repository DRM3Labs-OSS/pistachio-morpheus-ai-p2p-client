//! Stakes-on-hold query and withdraw route handlers.

use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;

/// GET /admin/api/wallet/stakes-on-hold — check user stakes on hold
pub async fn get_stakes_on_hold(
    State(client): State<Arc<MorpheusClient>>,
) -> Json<serde_json::Value> {
    let address = client.wallet().address().to_string();
    match client.contracts.get_user_stakes_on_hold_for(&address).await {
        Ok((available, on_hold)) => {
            let available_f = available.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
            let hold_f = on_hold.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
            Json(serde_json::json!({
                "available": format!("{:.4}", available_f),
                "onHold": format!("{:.4}", hold_f),
                "availableWei": available.to_string(),
                "onHoldWei": on_hold.to_string(),
                "message": format!("{:.4} MOR available to withdraw, {:.4} MOR still locked", available_f, hold_f),
            }))
        }
        Err(e) => Json(serde_json::json!({
            "error": format!("Failed to query on-hold stakes: {}", e),
            "available": "0",
            "onHold": "0",
        })),
    }
}

/// POST /admin/api/wallet/withdraw-stakes — withdraw available stakes
pub async fn withdraw_stakes(
    State(client): State<Arc<MorpheusClient>>,
    axum::Extension(chain_writes): axum::Extension<Arc<crate::chain_writes::ChainWriteStore>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match crate::operations::withdraw::run_withdraw(client, chain_writes, None).await {
        Ok(outcome) => {
            if let Some(tx_hash) = outcome.tx_hash {
                Ok(Json(serde_json::json!({
                    "success": true,
                    "withdrawn": format!("{:.4}", outcome.withdrawn),
                    "stillOnHold": format!("{:.4}", outcome.still_on_hold),
                    "txHash": tx_hash,
                    "message": format!("Withdrew {:.4} MOR! Tx: {}", outcome.withdrawn, tx_hash),
                })))
            } else {
                Ok(Json(serde_json::json!({
                    "success": true,
                    "withdrawn": "0.0000",
                    "stillOnHold": format!("{:.4}", outcome.still_on_hold),
                    "message": "No stakes available to withdraw right now.",
                })))
            }
        }
        Err(crate::operations::withdraw::WithdrawError::SigningClient(e)) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("Failed to create signing client: {}", e)})),
        )),
        Err(crate::operations::withdraw::WithdrawError::ReadHold(e)) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("Failed to check on-hold stakes: {}", e)})),
        )),
        Err(crate::operations::withdraw::WithdrawError::Failed(e)) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("Withdraw failed: {}", e)})),
        )),
    }
}
