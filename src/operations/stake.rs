//! Stake/open-session operation helpers.
//!
//! The manual route still owns the full user-facing create-session workflow.
//! This module keeps background preventive restake from embedding its own
//! signer/write body inside `session::manager`.

use std::sync::Arc;
use std::time::Duration;

use alloy::primitives::U256;

use crate::marketplace::MarketplaceCache;
use crate::receipt_store::ReceiptStore;
use crate::wallet::Wallet;
use crate::MorRpc;

pub async fn run_auto_restake(
    wallet: &Wallet,
    marketplace: &Arc<MarketplaceCache>,
    models_to_restake: &std::collections::HashMap<String, f64>,
    receipt_store: Option<&Arc<ReceiptStore>>,
    chain_write_lock: Option<&Arc<tokio::sync::Mutex<()>>>,
) {
    let rpc_url = crate::rpc::next_write_rpc();
    let signer = match crate::contracts::SigningContractClient::new(
        &rpc_url,
        wallet.private_key(),
        crate::contracts::DIAMOND_ADDRESS,
        crate::contracts::MOR_TOKEN_ADDRESS,
    )
    .await
    {
        Ok(signer) => signer,
        Err(e) => {
            tracing::warn!(
                "Auto-restake: failed to create signing client for preventive restake: {}",
                e
            );
            return;
        }
    };

    let data = marketplace.get().await;

    for (model_id, stake_mor) in models_to_restake {
        let model_id_lower = model_id.to_lowercase();
        let mut found_bid: Option<(&str, &str, &str, u128)> = None;

        for provider in &data.providers {
            for bid in &provider.bids {
                if bid.model_id.to_lowercase() == model_id_lower {
                    let price: u128 = bid.price_per_second.parse().unwrap_or(0);
                    found_bid = Some((&bid.bid_id, &provider.endpoint, &bid.model_name, price));
                    break;
                }
            }
            if found_bid.is_some() {
                break;
            }
        }

        let (bid_id_str, endpoint, model_name, price_per_second) = match found_bid {
            Some(b) => b,
            None => {
                tracing::warn!(
                    "Auto-restake: no active bid found for model {}; skipping",
                    &model_id[..18.min(model_id.len())]
                );
                continue;
            }
        };

        tracing::info!(
            "Auto-restake: re-staking {:.4} MOR on '{}' (bid: {})",
            stake_mor,
            model_name,
            &bid_id_str[..18.min(bid_id_str.len())]
        );

        let balance = match signer.get_mor_balance().await {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!("Auto-restake: failed to check balance: {}", e);
                continue;
            }
        };

        let stake_wei = U256::from((*stake_mor * 1e18) as u128);
        if balance < stake_wei {
            let balance_mor = balance.to::<u128>() as f64 / 1e18;
            tracing::warn!(
                "Auto-restake: insufficient balance ({:.4} MOR) for {:.4} MOR stake on '{}'",
                balance_mor,
                stake_mor,
                model_name
            );
            continue;
        }

        match signer.get_mor_allowance().await {
            Ok(allowance) if allowance < stake_wei => {
                tracing::info!("Auto-restake: approving MOR spending");
                if let Err(e) = signer.approve_mor(U256::MAX).await {
                    tracing::warn!("Auto-restake: failed to approve MOR: {}", e);
                    continue;
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
            Err(e) => {
                tracing::warn!("Auto-restake: failed to check allowance: {}", e);
                continue;
            }
            _ => {}
        }

        let mor_rpc = match MorRpc::new(wallet.private_key()) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!("Auto-restake: failed to create MOR RPC client: {}", e);
                continue;
            }
        };

        let spend = stake_wei.to_string();
        let (provider_addr, approval, approval_sig) =
            match mor_rpc.initiate_session(endpoint, bid_id_str, &spend).await {
                Ok(result) => result,
                Err(e) => {
                    tracing::warn!(
                        "Auto-restake: provider rejected session for '{}': {}",
                        model_name,
                        e
                    );
                    continue;
                }
            };

        tracing::info!(
            "Auto-restake: got provider approval from {} for '{}'",
            &provider_addr[..12.min(provider_addr.len())],
            model_name
        );

        let _chain_guard = if let Some(lock) = chain_write_lock {
            Some(lock.lock().await)
        } else {
            None
        };
        match signer
            .open_session_with_approval(stake_wei, approval, approval_sig)
            .await
        {
            Ok(tx_hash) => {
                tracing::info!(
                    "Auto-restake SUCCESS: '{}' ({:.4} MOR) tx: {}",
                    model_name,
                    stake_mor,
                    &tx_hash[..12.min(tx_hash.len())]
                );

                let now_secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let stake_mor_str = format!("{:.6}", stake_mor);
                let stipend_factor = 0.00315_f64;
                let ends_at = if price_per_second > 0 {
                    let stipend_wei = *stake_mor * stipend_factor * 1e18;
                    let duration_secs = (stipend_wei / price_per_second as f64) as u64;
                    now_secs + duration_secs.min(604800)
                } else {
                    let stipend_wei = *stake_mor * stipend_factor * 1e18;
                    let duration_secs = (stipend_wei / 1.0) as u64;
                    now_secs + duration_secs.min(604800)
                };

                if let Some(receipts) = receipt_store {
                    if let Err(e) = receipts.record_open(&crate::receipt_store::OpenedReceipt {
                        session_id: &tx_hash,
                        chain_session_id: None,
                        bid_id: bid_id_str,
                        provider: &provider_addr,
                        model_id: model_id,
                        opened_at: now_secs,
                        opened_tx_hash: &tx_hash,
                        opened_block: None,
                        price_per_second: &price_per_second.to_string(),
                        stake_mor: &stake_mor_str,
                        ends_at,
                    }) {
                        tracing::warn!(
                            "Auto-restake: receipt_store.record_open failed (non-fatal): {}",
                            e
                        );
                    }
                }
            }
            Err(e) => {
                tracing::warn!(
                    "Auto-restake: failed to open session for '{}': {}",
                    model_name,
                    e
                );
            }
        }

        tokio::time::sleep(Duration::from_millis(3000)).await;
    }
}
