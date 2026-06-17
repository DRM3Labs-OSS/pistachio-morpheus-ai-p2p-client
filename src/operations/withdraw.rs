//! Withdraw stakes-on-hold operation.
//!
//! This module owns the withdraw write path so callers do not each construct
//! their own signing client and independently decide/write.

use std::sync::Arc;

use crate::chain_writes::{ChainWriteKind, ChainWriteStore};
use crate::MorpheusClient;

#[derive(Debug)]
pub enum WithdrawError {
    SigningClient(String),
    ReadHold(String),
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct WithdrawOutcome {
    pub withdrawn: f64,
    pub still_on_hold: f64,
    pub tx_hash: Option<String>,
}

pub async fn run_withdraw(
    client: Arc<MorpheusClient>,
    chain_writes: Arc<ChainWriteStore>,
    operation_id: Option<&str>,
) -> Result<WithdrawOutcome, WithdrawError> {
    let signing_client = client
        .get_signing_client()
        .await
        .ok_or_else(|| WithdrawError::SigningClient("No signing client".to_string()))?;

    let (available, on_hold) = signing_client
        .get_user_stakes_on_hold()
        .await
        .map_err(|e| WithdrawError::ReadHold(e.to_string()))?;

    let available_f = available.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
    let hold_f = on_hold.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;

    if available.is_zero() {
        return Ok(WithdrawOutcome {
            withdrawn: 0.0,
            still_on_hold: hold_f,
            tx_hash: None,
        });
    }

    tracing::info!("Withdrawing {:.4} MOR from on-hold stakes", available_f);

    let _chain_guard = client.chain_write_lock.lock().await;
    let tx_hash = signing_client
        .withdraw_user_stakes()
        .await
        .map_err(|e| WithdrawError::Failed(e.to_string()))?;

    let wallet_addr = client.config.wallet_address.clone().unwrap_or_default();
    let _ = chain_writes.record(
        ChainWriteKind::WithdrawStakes,
        &wallet_addr,
        None,
        &tx_hash,
        operation_id,
        Some(&serde_json::json!({
            "withdrawnMor": format!("{:.4}", available_f),
            "stillOnHoldMor": format!("{:.4}", hold_f),
        })),
    );

    Ok(WithdrawOutcome {
        withdrawn: available_f,
        still_on_hold: hold_f,
        tx_hash: Some(tx_hash),
    })
}
