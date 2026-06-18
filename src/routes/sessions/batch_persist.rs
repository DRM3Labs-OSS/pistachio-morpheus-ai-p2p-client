//! Result-persistence loop for `batch_create_sessions`.

use std::sync::Arc;

use crate::MorpheusClient;

use super::batch_helpers::StakeResult;

/// Persist the outcome of each batch openSession tx: chain-write record, local
/// session, metadata, receipt, telemetry, and model mapping. Returns the
/// per-model result rows plus the staked/failed counts.
#[allow(clippy::too_many_arguments)]
pub(super) async fn persist_batch_results(
    client: &Arc<MorpheusClient>,
    chain_writes: &Arc<crate::chain_writes::ChainWriteStore>,
    receipts: &Arc<crate::receipt_store::ReceiptStore>,
    models: &[String],
    stake_results: Vec<StakeResult>,
    stake_wei: alloy::primitives::U256,
    stake_mor: f64,
    now_secs: u64,
) -> (Vec<serde_json::Value>, u32, u32) {
    let stipend_factor = 0.00315_f64;
    let mut staked_count = 0u32;
    let mut failed_count = 0u32;
    let mut all_results: Vec<serde_json::Value> = Vec::new();

    for (i, (success, session_id, error, elapsed)) in stake_results.into_iter().enumerate() {
        let model = &models[i];
        if success {
            staked_count += 1;
            let sid = session_id.clone().unwrap_or_default();
            let _ = chain_writes.record(
                crate::chain_writes::ChainWriteKind::StakeSession,
                client.config.wallet_address.as_deref().unwrap_or(""),
                None,
                &sid,
                None,
                Some(&serde_json::json!({"model": model, "stakeMor": stake_mor})),
            );
            let bids = client.find_all_bids_from_cache(model).await;
            if let Some((provider_addr, bid_id_str, bid_endpoint, _, model_id_str, price_ps)) =
                bids.into_iter().next()
            {
                let dur_secs = if price_ps > 0 {
                    ((stake_mor * stipend_factor * 1e18) / price_ps as f64) as u64
                } else {
                    604800
                };
                let model_id_hex = format!(
                    "0x{}",
                    hex::encode(crate::hex_to_bytes32(&model_id_str).unwrap_or_default())
                )
                .to_lowercase();
                let mid = model_id_hex.clone();
                let ep = bid_endpoint.clone();
                let ep_for_telem = bid_endpoint.clone();
                let local = crate::session::Session {
                    id: sid.clone(),
                    provider: provider_addr.to_lowercase(),
                    model_id: model_id_hex,
                    bid_id: bid_id_str.to_lowercase(),
                    opened_at: now_secs,
                    expires_at: now_secs + dur_secs,
                    stake_amount: stake_wei.to_string(),
                    price_per_second: price_ps.to_string(),
                    provider_endpoint: bid_endpoint,
                    in_use: false,
                    source: crate::session::SessionSource::Local,
                };
                #[cfg(feature = "serve")]
                if let Some(ref meta) = client.session_meta {
                    let _ = meta.upsert(&crate::session_meta_store::SessionMeta {
                        session_id: sid.clone(),
                        model_name: model.clone(),
                        model_id: mid.clone(),
                        bid_id: bid_id_str.to_lowercase(),
                        provider: provider_addr.to_lowercase(),
                        provider_endpoint: ep,
                        stake_mor: format!("{:.4}", stake_mor),
                        ends_at: now_secs + dur_secs,
                    });
                }
                if let Err(e) = receipts.record_open(&crate::receipt_store::OpenedReceipt {
                    session_id: &sid,
                    chain_session_id: None,
                    bid_id: &bid_id_str,
                    provider: &provider_addr,
                    model_id: &mid,
                    opened_at: now_secs,
                    opened_tx_hash: &sid,
                    opened_block: None,
                    price_per_second: &price_ps.to_string(),
                    stake_mor: &format!("{:.6}", stake_mor),
                    ends_at: now_secs + dur_secs,
                }) {
                    tracing::warn!("batch receipt_store.record_open failed (non-fatal): {}", e);
                }
                client.session_manager.add_session_local(local).await;
                client.add_model_mapping(model, &mid).await;
                if let Some(ref telem) = client.telemetry {
                    let mut evt = crate::telemetry_store::TelemetryEvent::session_open(model);
                    evt.session_id = Some(sid.clone());
                    evt.provider = Some(provider_addr.clone());
                    evt.provider_endpoint = Some(ep_for_telem);
                    evt.bid_id = Some(bid_id_str.clone());
                    evt.stake_mor = Some(stake_mor);
                    evt.tx_hash = Some(sid.clone());
                    evt.total_ms = Some(elapsed as i64);
                    telem.record(&evt);
                }
            }
            all_results.push(serde_json::json!({
                "model": model,
                "success": true,
                "sessionId": sid,
                "stakeMs": elapsed,
            }));
        } else {
            failed_count += 1;
            let err_str = error.unwrap_or_else(|| "Unknown error".into());
            client.auto_reset_nonce_on_error(&err_str).await;
            all_results.push(serde_json::json!({
                "model": model,
                "success": false,
                "error": err_str,
                "stakeMs": elapsed,
            }));
        }
    }

    (all_results, staked_count, failed_count)
}
