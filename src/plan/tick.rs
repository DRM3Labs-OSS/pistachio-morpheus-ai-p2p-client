use super::evaluate::{build_session_map, evaluate_targets};
use super::manager::{now_millis, PlanManager, TICK_INTERVAL_MS};
use super::tick_helpers::{
    fetch_model_aliases, fetch_wallet_balance, log_excess, reclaim_expired, withdraw_on_hold,
};
use super::tick_renew::renew_expiring;
use super::types::*;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Clone)]
pub(crate) struct SessionInfo {
    pub(crate) _model_id: String,
    pub(crate) count: u32,
    pub(crate) earliest_expiry: u64,
    pub(crate) total_stake_mor: f64,
    pub(crate) details: Vec<SessionDetail>,
}

#[derive(Clone)]
pub(crate) struct SessionDetail {
    pub(crate) _session_id: String,
    pub(crate) expires_at: u64,
    pub(crate) _stake_mor: f64,
}

pub(crate) async fn tick_loop(port: u16, manager: Arc<RwLock<PlanManager>>) {
    let mut headers = reqwest::header::HeaderMap::new();
    if let Ok(key) = std::env::var("GATEWAY_API_KEY") {
        if let Ok(val) = reqwest::header::HeaderValue::from_str(&format!("Bearer {}", key)) {
            headers.insert(reqwest::header::AUTHORIZATION, val);
        }
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .default_headers(headers)
        .build()
        .unwrap_or_default();

    let base = format!("http://127.0.0.1:{}", port);

    loop {
        {
            let mgr = manager.read().await;
            if mgr.plan.is_none() {
                tracing::debug!("Plan tick: no plan set, sleeping");
                drop(mgr);
                tokio::time::sleep(tokio::time::Duration::from_millis(TICK_INTERVAL_MS)).await;
                continue;
            }
            if matches!(mgr.state, ManagerState::Paused) {
                tracing::debug!("Plan tick: paused, sleeping");
                drop(mgr);
                tokio::time::sleep(tokio::time::Duration::from_millis(TICK_INTERVAL_MS)).await;
                continue;
            }
        }

        {
            let wallet_resp = client
                .get(format!("{}/admin/api/wallet", base))
                .send()
                .await;
            let has_wallet = if let Ok(resp) = wallet_resp {
                if let Ok(data) = resp.json::<serde_json::Value>().await {
                    let addr = data["address"]
                        .as_str()
                        .unwrap_or("0x0000000000000000000000000000000000000000");
                    addr != "0x0000000000000000000000000000000000000000"
                } else {
                    false
                }
            } else {
                false
            };
            if !has_wallet {
                tracing::warn!("Plan tick: wallet check failed, sleeping");
                tokio::time::sleep(tokio::time::Duration::from_millis(TICK_INTERVAL_MS)).await;
                continue;
            }
            tracing::info!("Plan tick: wallet verified, running tick_once");
        }

        if let Err(e) = tick_once(&client, &base, &manager).await {
            let msg = format!("Tick error: {}", e);
            tracing::error!("{}", msg);
            crate::logs::log(crate::logs::LogEntry::new(
                crate::logs::LogLevel::Error,
                crate::logs::LogCategory::Plan,
                &msg,
            ))
            .await;
            let mut mgr = manager.write().await;
            mgr.push_log(PlanLogEntry {
                timestamp: now_millis(),
                action: "error".into(),
                model_id: String::new(),
                display_name: String::new(),
                message: msg,
                mor_amount: None,
                success: false,
                error: Some(e.to_string()),
                tx_hash: None,
            });
        }

        {
            let mut mgr = manager.write().await;
            mgr.last_tick_at = now_millis();
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(TICK_INTERVAL_MS)).await;
    }
}

async fn tick_once(
    client: &reqwest::Client,
    base: &str,
    manager: &Arc<RwLock<PlanManager>>,
) -> Result<(), String> {
    let sessions_resp = client
        .get(format!("{}/admin/api/sessions", base))
        .send()
        .await
        .map_err(|e| format!("GET /api/sessions: {}", e))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("parse sessions: {}", e))?;

    let session_list = sessions_resp["sessions"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    let (plan_targets, plan_mode): (Vec<PlanModelTarget>, AllocationMode);
    {
        let mgr = manager.read().await;
        if let Some(p) = mgr.plan.as_ref() {
            plan_targets = p.targets.clone();
            plan_mode = p.mode.clone();
        } else {
            plan_targets = Vec::new();
            plan_mode = AllocationMode::Fixed;
        }
    }

    if plan_targets.is_empty() {
        return Ok(());
    }

    let (wallet_mor, staked_mor) =
        fetch_wallet_balance(client, base, &plan_mode, &session_list).await;
    let total_mor = wallet_mor + staked_mor;

    let model_name_aliases = fetch_model_aliases(client, base).await;
    let session_map = build_session_map(&session_list, &model_name_aliases);

    let (statuses, models_under, models_over) = evaluate_targets(
        &plan_targets,
        &plan_mode,
        &session_map,
        wallet_mor,
        total_mor,
        manager,
    )
    .await;

    {
        let mut mgr = manager.write().await;
        mgr.model_statuses = statuses;
    }

    reclaim_expired(client, base, manager).await;

    {
        let mgr = manager.read().await;
        for s in &mgr.model_statuses {
            tracing::debug!(
                "Plan: {} target={:?} (delta={}, failures={})",
                s.display_name,
                s.target(),
                s.delta,
                s.failure_count,
            );
        }
    }

    if models_under.is_empty() && models_over.is_empty() {
        tracing::debug!("Plan: all models at target, no creates/withdraws needed");
        renew_expiring(client, base, manager, &session_list).await;
        return Ok(());
    }

    withdraw_on_hold(client, base, manager).await;
    log_excess(manager, &models_over).await;
    let had_under = !models_under.is_empty();
    super::staking::create_missing(client, base, manager, models_under).await;
    if had_under {
        // Kick the chain cache so the next tick sees newly created sessions
        // immediately instead of waiting for the 60s background refresh.
        let _ = client
            .post(format!("{}/admin/api/sessions/refresh", base))
            .send()
            .await;
    }
    renew_expiring(client, base, manager, &session_list).await;

    Ok(())
}

