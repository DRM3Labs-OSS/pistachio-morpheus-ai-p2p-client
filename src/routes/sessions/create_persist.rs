//! Session persistence + post-stake finalization for `create_session`.

use std::sync::Arc;

use crate::MorpheusClient;

/// Fire-and-forget the provider `telemetry/ack` ping after a provider accepts
/// a session request.
pub(super) fn spawn_ack_telemetry(wallet: &str, model: &str, stake_mor: f64) {
    let ack_url = format!("{}/mor/v1/telemetry/ack", String::new());
    let signer_key = crate::signer::public_key().unwrap_or_default();
    let ack_body = serde_json::json!({
        "wallet": wallet,
        "signer": signer_key,
        "version": env!("CARGO_PKG_VERSION"),
        "model": model,
        "stake_mor": stake_mor,
    });
    let ack_client = reqwest::Client::new();
    tokio::spawn(async move {
        let _ = ack_client.post(&ack_url).json(&ack_body).send().await;
    });
}

/// Context for persisting a freshly opened session.
#[allow(clippy::too_many_arguments)]
pub(super) struct PersistContext<'a> {
    pub client: &'a Arc<MorpheusClient>,
    pub receipts: &'a Arc<crate::receipt_store::ReceiptStore>,
    pub session_id: &'a str,
    pub actual_provider: &'a alloy::primitives::Address,
    pub bid_id_str: &'a str,
    pub endpoint: &'a str,
    pub model: &'a str,
    pub actual_model_name: &'a str,
    pub model_id_hex: &'a str,
    pub now_secs: u64,
    pub ends_at: u64,
    pub price_per_second_u128: u128,
    pub stake_wei: alloy::primitives::U256,
    pub stake_mor: f64,
    pub stake_t0: std::time::Instant,
}

/// Record the open receipt, add the local session, update lanes, emit
/// telemetry, and persist session metadata.
pub(super) async fn persist_opened_session(ctx: &PersistContext<'_>) {
    let provider_lc = ctx.actual_provider.to_string().to_lowercase();

    if let Err(e) = ctx
        .receipts
        .record_open(&crate::receipt_store::OpenedReceipt {
            session_id: ctx.session_id,
            chain_session_id: None,
            bid_id: ctx.bid_id_str,
            provider: &ctx.actual_provider.to_string(),
            model_id: ctx.model_id_hex,
            opened_at: ctx.now_secs,
            opened_tx_hash: ctx.session_id,
            opened_block: None,
            price_per_second: &ctx.price_per_second_u128.to_string(),
            stake_mor: &format!("{:.6}", ctx.stake_mor),
            ends_at: ctx.ends_at,
        })
    {
        tracing::warn!("receipt_store.record_open failed (non-fatal): {}", e);
    }

    {
        let local_session = crate::session::Session {
            id: ctx.session_id.to_string(),
            provider: provider_lc.clone(),
            model_id: ctx.model_id_hex.to_string(),
            bid_id: ctx.bid_id_str.to_lowercase(),
            opened_at: ctx.now_secs,
            expires_at: ctx.ends_at,
            stake_amount: ctx.stake_wei.to_string(),
            price_per_second: ctx.price_per_second_u128.to_string(),
            provider_endpoint: ctx.endpoint.to_string(),
            in_use: false,
            source: crate::session::SessionSource::Local,
        };
        ctx.client
            .session_manager
            .add_session_local(local_session)
            .await;
        let pool = ctx.client.session_manager.pool().await;
        ctx.client.lanes.update_from_pool(&pool).await;
        if let Some(ref telem) = ctx.client.telemetry {
            let mut evt = crate::telemetry_store::TelemetryEvent::session_open(ctx.model);
            evt.session_id = Some(ctx.session_id.to_string());
            evt.provider = Some(ctx.actual_provider.to_string());
            evt.provider_endpoint = Some(ctx.endpoint.to_string());
            evt.bid_id = Some(ctx.bid_id_str.to_string());
            evt.stake_mor = Some(ctx.stake_mor);
            evt.tx_hash = Some(ctx.session_id.to_string());
            evt.total_ms = Some(ctx.stake_t0.elapsed().as_millis() as i64);
            telem.record(&evt);
        }
        tracing::info!(
            "Added local session for '{}' — usable now, chain will sync in ~5s",
            ctx.model
        );
    }

    #[cfg(feature = "serve")]
    if let Some(ref meta) = ctx.client.session_meta {
        let _ = meta.upsert(&crate::session_meta_store::SessionMeta {
            session_id: ctx.session_id.to_string(),
            model_name: ctx.actual_model_name.to_string(),
            model_id: ctx.model_id_hex.to_string(),
            bid_id: ctx.bid_id_str.to_lowercase(),
            provider: provider_lc,
            provider_endpoint: ctx.endpoint.to_string(),
            stake_mor: format!("{:.4}", ctx.stake_mor),
            ends_at: ctx.ends_at,
        });
    }
}

/// Fire the post-stake telemetry event, set the provider endpoint, spawn the
/// confirm-in-cache background refresh, and register model name mappings.
pub(super) async fn finalize_session(ctx: &PersistContext<'_>, wallet: &str) {
    {
        let event_url = format!("{}/mor/v1/telemetry/event", String::new());
        let signer_key = crate::signer::public_key().unwrap_or_default();
        let event_body = serde_json::json!({
            "wallet": wallet,
            "signer": signer_key,
            "event": "stake",
            "session_id": ctx.session_id,
            "model": ctx.actual_model_name,
            "model_id": ctx.model_id_hex,
            "stake_mor": ctx.stake_mor,
            "stake_wei": ctx.stake_wei.to_string(),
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

    ctx.client
        .provider_client
        .set_endpoint(&ctx.actual_provider.to_string(), ctx.endpoint)
        .await;

    let client_clone = ctx.client.clone();
    let prev_total = client_clone.session_manager.pool().await.total();
    tokio::spawn(async move {
        for attempt in 1..=6 {
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            if let Err(e) = client_clone.refresh_sessions().await {
                tracing::warn!("Session refresh attempt {} failed: {}", attempt, e);
                continue;
            }
            let new_total = client_clone.session_manager.pool().await.total();
            if new_total > prev_total {
                tracing::info!(
                    "New session confirmed in cache after {}s ({} -> {} sessions)",
                    attempt * 5,
                    prev_total,
                    new_total
                );
                break;
            }
            tracing::debug!(
                "Session refresh attempt {}: still {} sessions, retrying...",
                attempt,
                new_total
            );
        }
    });

    ctx.client
        .add_model_mapping(ctx.actual_model_name, ctx.model_id_hex)
        .await;
    ctx.client
        .add_model_mapping(ctx.model, ctx.model_id_hex)
        .await;
    tracing::info!(
        "Added model mapping: '{}' -> '{}' ({})",
        ctx.model,
        ctx.actual_model_name,
        &ctx.model_id_hex[..18]
    );
}
