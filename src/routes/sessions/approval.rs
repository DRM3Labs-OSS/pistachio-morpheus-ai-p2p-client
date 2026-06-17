use std::sync::Arc;

use axum::http::StatusCode;
use axum::Json;

use crate::MorpheusClient;

pub(crate) async fn check_balances(
    client: &Arc<MorpheusClient>,
    wallet: &str,
    stake_mor: f64,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    use alloy::providers::Provider;
    let eth_check = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        client
            .contracts
            .provider
            .get_balance(alloy::primitives::Address::from_str(wallet).unwrap_or_default()),
    )
    .await;
    match eth_check {
        Ok(Ok(eth)) => {
            let min_gas = alloy::primitives::U256::from(50_000_000_000_000u64);
            if eth < min_gas {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(
                        serde_json::json!({"error": "No ETH for gas. Fund your wallet on Base with at least 0.0001 ETH."}),
                    ),
                ));
            }
        }
        Ok(Err(e)) => tracing::warn!("ETH balance check failed (proceeding): {}", e),
        Err(_) => tracing::warn!("ETH balance check timed out (proceeding)"),
    }
    let mor_check = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        client.contracts.get_mor_balance(client.wallet.address()),
    )
    .await;
    if let Ok(Ok(balance)) = mor_check {
        let balance_mor: f64 = balance.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
        if balance_mor < stake_mor {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(
                    serde_json::json!({"error": format!("Insufficient MOR balance. Have {:.4}, need {} MOR", balance_mor, stake_mor)}),
                ),
            ));
        }
    }
    Ok(())
}

use std::str::FromStr;

pub(crate) async fn ensure_mor_approval(
    signing_client: &Arc<crate::contracts::SigningContractClient>,
    stake_wei: alloy::primitives::U256,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static APPROVED: AtomicBool = AtomicBool::new(false);
    if APPROVED.load(Ordering::Relaxed) {
        return Ok(());
    }
    let allowance = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        signing_client.get_mor_allowance(),
    )
    .await
    .unwrap_or(Ok(alloy::primitives::U256::ZERO))
    .unwrap_or_default();
    if allowance < stake_wei {
        let max_approval = alloy::primitives::U256::MAX;
        match tokio::time::timeout(
            std::time::Duration::from_secs(30),
            signing_client.approve_mor(max_approval),
        )
        .await
        {
            Ok(Err(e)) => {
                tracing::error!("MOR approval failed: {}", e);
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": "Failed to approve MOR spending."})),
                ));
            }
            Err(_) => {
                tracing::error!("MOR approval timed out after 30s");
                return Err((
                    StatusCode::GATEWAY_TIMEOUT,
                    Json(
                        serde_json::json!({"error": "MOR approval timed out. RPC may be overloaded."}),
                    ),
                ));
            }
            Ok(Ok(_)) => {}
        }
    }
    APPROVED.store(true, Ordering::Relaxed);
    Ok(())
}

pub(crate) async fn classify_session_error(
    error_str: &str,
    client: &Arc<MorpheusClient>,
    bid_id_str: &str,
) -> String {
    if error_str.contains("429")
        || error_str.contains("rate limit")
        || error_str.contains("over rate")
        || error_str.contains("Monthly capacity limit exceeded")
    {
        crate::alerts::set(
            "rpc_rate_limit",
            crate::alerts::AlertSeverity::Critical,
            "Blockchain RPC Rate Limited",
            "Base RPC rate limited (429). Staking, session closes, and chain writes are failing. Check Settings > RPC to add a reliable endpoint, or wait for the rate limit to reset.",
        );
        "RPC rate limited. Your Base chain RPC may be exhausted. Check Settings for RPC configuration.".to_string()
    } else if error_str.contains("nonce too low") {
        "Transaction nonce conflict. Nonce has been auto-reset. Try again.".to_string()
    } else if error_str.contains("0xf4d7eed5") {
        "Session too short. Increase your stake amount (10 MOR = ~23 min, 100 MOR = ~3.8 hrs). MOR is locked temporarily, not spent.".to_string()
    } else if error_str.contains("0x69edda4d") {
        "Provider approval expired. Please try again.".to_string()
    } else if error_str.contains("0x453ede6a") {
        "Provider signature invalid. The provider may be misconfigured.".to_string()
    } else if error_str.contains("0x1de03f33") {
        client.quarantine_bid(bid_id_str).await;
        let _ = client.marketplace.load().await;
        "This model was removed by the provider. Try a different model.".to_string()
    } else if error_str.contains("0x63e209ea") {
        "Stake amount too low. Minimum is 2 MOR.".to_string()
    } else if error_str.contains("0x") && error_str.contains("revert") {
        "Contract rejected the transaction. The provider may be offline or the approval invalid."
            .to_string()
    } else {
        error_str.to_string()
    }
}
