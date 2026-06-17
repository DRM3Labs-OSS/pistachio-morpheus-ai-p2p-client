//! Single-session close operation.
//!
//! Route handlers and background actors should call this module instead of
//! constructing their own signing client. Keeping the write body here is the
//! first step toward one owner per accounting mutation path.

use std::sync::Arc;

use super::close_provider::fetch_close_report;
// Re-exported so external paths `operations::close::request_provider_report_*`
// keep working after the provider helpers moved to `close_provider`.
pub(crate) use super::close_provider::{
    request_provider_report_for_known_provider, request_provider_report_for_session,
};
use crate::chain_writes::{ChainWriteKind, ChainWriteStore};
use crate::receipt_store::{ClosedReceipt, ReceiptStore};
use crate::MorpheusClient;

#[derive(Debug)]
pub enum CloseError {
    SigningClient(String),
    Pending(String),
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum CloseOutcome {
    Closed { session_id: String, tx_hash: String },
    AlreadyClosed { session_id: String },
}

pub async fn run_close(
    client: Arc<MorpheusClient>,
    session_id: [u8; 32],
    chain_writes: Arc<ChainWriteStore>,
    receipts: Arc<ReceiptStore>,
    operation_id: Option<&str>,
) -> Result<CloseOutcome, CloseError> {
    let session_id_full = format!("0x{}", hex::encode(session_id));
    let close_t0 = std::time::Instant::now();
    let signing_client = client
        .get_signing_client()
        .await
        .ok_or_else(|| CloseError::SigningClient("No signing client".to_string()))?;

    tracing::info!("Closing session {}...", &session_id_full[..18]);

    let close_model_name = {
        let pool = client.session_manager.pool().await;
        let raw_id = pool
            .sessions
            .iter()
            .find_map(|(model_id, sessions)| {
                sessions
                    .iter()
                    .find(|s| s.id == session_id_full)
                    .map(|_| model_id.clone())
            })
            .or_else(|| {
                pool.expired
                    .iter()
                    .find(|e| e.id == session_id_full)
                    .map(|e| e.model_id.clone())
            });
        drop(pool);
        match raw_id {
            Some(id) => Some(client.resolve_model_name(&id).await),
            None => None,
        }
    };

    if signing_client
        .get_session(session_id)
        .await
        .map(|info| !info.closed_at.is_zero())
        .unwrap_or(false)
    {
        tracing::info!(
            "Session {} confirmed closed on-chain, removing from cache",
            &session_id_full[..18]
        );
        let mut pool = client.session_manager.pool_mut().await;
        pool.remove_session(&session_id_full);
        pool.remove_expired(&session_id_full);
        if let Some(ref telem) = client.telemetry {
            let mut evt = crate::telemetry_store::TelemetryEvent::session_close(&session_id_full);
            evt.model = close_model_name.clone();
            evt.total_ms = Some(close_t0.elapsed().as_millis() as i64);
            telem.record(&evt);
        }
        client.chain_session_cache.mark_closed(session_id).await;
        return Ok(CloseOutcome::AlreadyClosed {
            session_id: session_id_full,
        });
    }

    let provider_report =
        fetch_close_report(&client, &signing_client, session_id, &session_id_full).await;

    let _chain_guard = client.chain_write_lock.lock().await;
    match signing_client
        .close_expired_session(session_id, provider_report)
        .await
    {
        Ok(tx_hash) => {
            let wallet_addr_full = client.config.wallet_address.clone().unwrap_or_default();
            let _ = chain_writes.record(
                ChainWriteKind::CloseSingle,
                &wallet_addr_full,
                Some(&session_id_full),
                &tx_hash,
                operation_id,
                None,
            );

            let now_secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if let Err(e) = receipts.record_close(&ClosedReceipt {
                chain_session_id: &session_id_full,
                closed_at: now_secs,
                closed_tx_hash: &tx_hash,
                closed_block: None,
            }) {
                tracing::warn!("receipt_store.record_close failed (non-fatal): {}", e);
            }

            {
                let mut pool = client.session_manager.pool_mut().await;
                pool.remove_session(&session_id_full);
                pool.remove_expired(&session_id_full);
            }

            tracing::info!("Session {} closed, tx: {}", &session_id_full[..18], tx_hash);
            if let Some(ref telem) = client.telemetry {
                let mut evt =
                    crate::telemetry_store::TelemetryEvent::session_close(&session_id_full);
                evt.model = close_model_name.clone();
                evt.tx_hash = Some(tx_hash.clone());
                evt.total_ms = Some(close_t0.elapsed().as_millis() as i64);
                telem.record(&evt);
            }
            client.chain_session_cache.mark_closed(session_id).await;
            client.chain_session_cache.invalidate();
            report_unstake_telemetry(&client, &session_id_full, &tx_hash);

            Ok(CloseOutcome::Closed {
                session_id: session_id_full,
                tx_hash,
            })
        }
        Err(e) => {
            let actually_closed = signing_client
                .get_session(session_id)
                .await
                .map(|info| !info.closed_at.is_zero())
                .unwrap_or(false);

            if actually_closed {
                tracing::info!(
                    "Session {} confirmed closed on-chain, removing from cache",
                    &session_id_full[..18]
                );
                let mut pool = client.session_manager.pool_mut().await;
                pool.remove_session(&session_id_full);
                pool.remove_expired(&session_id_full);
                client.chain_session_cache.mark_closed(session_id).await;
                return Ok(CloseOutcome::AlreadyClosed {
                    session_id: session_id_full,
                });
            }

            tracing::warn!(
                "Failed to close session {} (NOT confirmed closed on-chain): {}",
                &session_id_full[..18],
                e
            );
            let err_str = e.to_string();
            client.auto_reset_nonce_on_error(&err_str).await;
            if err_str.contains("replacement transaction underpriced")
                || err_str.contains("already known")
                || err_str.contains("nonce too low")
            {
                return Err(CloseError::Pending(
                    "Nonce conflict (auto-reset). Wait ~10s for pending tx to confirm, then retry."
                        .to_string(),
                ));
            }

            Err(CloseError::Failed(format!(
                "Failed to close session: {}",
                e
            )))
        }
    }
}

fn report_unstake_telemetry(client: &MorpheusClient, session_id: &str, tx_hash: &str) {
    let event_url = format!("{}/mor/v1/telemetry/event", String::new());
    let wallet_addr = client.config.wallet_address.clone().unwrap_or_default();
    let signer_key = crate::signer::public_key().unwrap_or_default();
    let event_body = serde_json::json!({
        "wallet": wallet_addr,
        "signer": signer_key,
        "event": "unstake",
        "session_id": session_id,
        "tx_hash": tx_hash,
        "version": env!("CARGO_PKG_VERSION"),
    });
    let telemetry_client = reqwest::Client::new();
    tokio::spawn(async move {
        let _ = telemetry_client
            .post(&event_url)
            .json(&event_body)
            .send()
            .await;
    });
}

