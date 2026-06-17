//! Per-tick HTTP side effects for the plan loop: balance/alias fetches,
//! expired-session reclaim, on-hold withdraw and excess logging. Renewal lives
//! in `tick_renew`. Split out of `tick.rs` to keep the loop readable.

use super::manager::{log_action, now_millis, PlanManager};
use super::tick::SessionInfo;
use super::types::*;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

pub(super) async fn fetch_wallet_balance(
    client: &reqwest::Client,
    base: &str,
    plan_mode: &AllocationMode,
    session_list: &[serde_json::Value],
) -> (f64, f64) {
    if *plan_mode != AllocationMode::Percentage {
        return (0.0, 0.0);
    }
    let wallet_resp = client
        .get(format!("{}/admin/api/wallet", base))
        .send()
        .await;
    let wallet_mor = if let Ok(resp) = wallet_resp {
        if let Ok(data) = resp.json::<serde_json::Value>().await {
            data["mor"].as_str().unwrap_or("0").parse().unwrap_or(0.0)
        } else {
            0.0
        }
    } else {
        0.0
    };
    let staked_mor = session_list.iter().fold(0.0, |acc, entry| {
        let stake: f64 = entry["totalStakeMor"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        acc + stake
    });
    (wallet_mor, staked_mor)
}

pub(super) async fn fetch_model_aliases(
    client: &reqwest::Client,
    base: &str,
) -> HashMap<String, Vec<String>> {
    let mut aliases: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(resp) = client
        .get(format!("{}/inference/api/models", base))
        .send()
        .await
    {
        if let Ok(data) = resp.json::<serde_json::Value>().await {
            if let Some(models) = data["models"].as_array() {
                for m in models {
                    let id = m["id"].as_str().unwrap_or_default().to_lowercase();
                    let name = m["name"].as_str().unwrap_or_default().to_lowercase();
                    if !id.is_empty() && !name.is_empty() && id != name {
                        aliases.entry(name.clone()).or_default().push(id.clone());
                        aliases.entry(id.clone()).or_default().push(name.clone());
                    }
                }
            }
        }
    }
    aliases
}

pub(super) async fn reclaim_expired(
    client: &reqwest::Client,
    base: &str,
    manager: &Arc<RwLock<PlanManager>>,
) {
    match client
        .post(format!("{}/admin/api/sessions/close-expired", base))
        .send()
        .await
    {
        Ok(resp) => {
            if let Ok(data) = resp.json::<serde_json::Value>().await {
                let reclaimed: f64 = data["totalReclaimedMor"]
                    .as_str()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0);
                let count = data["closedCount"].as_u64().unwrap_or(0);
                let funding_issue = data["fundingPoolIssue"].as_bool().unwrap_or(false);
                if funding_issue {
                    tracing::error!("Plan: FUNDING POOL DRAINED — session closes failing network-wide. MOR is safe but locked.");
                    log_action(manager, "warning", "", "", "Morpheus funding pool may be drained. Session closes failing network-wide. Your MOR is safe but locked until the protocol multisig replenishes it.", None, false, None, None).await;
                }
                if count > 0 {
                    tracing::info!(
                        "Plan: reclaimed {:.4} MOR from {} expired sessions",
                        reclaimed,
                        count
                    );
                    log_action(
                        manager,
                        "reclaim",
                        "",
                        "",
                        &format!(
                            "Reclaimed {:.4} MOR from {} expired sessions",
                            reclaimed, count
                        ),
                        Some(reclaimed),
                        true,
                        None,
                        None,
                    )
                    .await;
                }
            }
        }
        Err(e) => {
            tracing::warn!("Plan: close-expired failed: {}", e);
        }
    };
}

pub(super) async fn withdraw_on_hold(
    client: &reqwest::Client,
    base: &str,
    manager: &Arc<RwLock<PlanManager>>,
) {
    let stakes_resp = client
        .get(format!("{}/admin/api/wallet/stakes-on-hold", base))
        .send()
        .await;
    if let Ok(resp) = stakes_resp {
        if let Ok(data) = resp.json::<serde_json::Value>().await {
            let available: f64 = data["availableMor"]
                .as_str()
                .unwrap_or("0")
                .parse()
                .unwrap_or(0.0);
            if available > 0.0 {
                tracing::info!("Plan: withdrawing {:.4} MOR from on-hold stakes", available);
                let _ = client
                    .post(format!("{}/admin/api/wallet/withdraw-stakes", base))
                    .send()
                    .await;
                log_action(
                    manager,
                    "withdraw",
                    "",
                    "",
                    &format!("Withdrew {:.4} MOR from on-hold stakes", available),
                    Some(available),
                    true,
                    None,
                    None,
                )
                .await;
            }
        }
    }
}

pub(super) async fn log_excess(
    manager: &Arc<RwLock<PlanManager>>,
    models_over: &[(PlanModelTarget, SessionInfo)],
) {
    if models_over.is_empty() {
        return;
    }
    for (target, info) in models_over {
        let excess = info.count as i32 - target.target_sessions as i32;
        if excess <= 0 {
            continue;
        }
        let soonest = info.details.iter().map(|d| d.expires_at).min().unwrap_or(0);
        let soonest_secs = if soonest > now_millis() / 1000 {
            soonest - now_millis() / 1000
        } else {
            0
        };
        let msg = format!("{} has {} excess session(s) — letting expire naturally (soonest in {}s) to avoid 1-day hold", target.display_name, excess, soonest_secs);
        tracing::info!("Plan: {}", msg);
        log_action(
            manager,
            "wait-expire",
            &target.model_id,
            &target.display_name,
            &msg,
            None,
            true,
            None,
            None,
        )
        .await;
    }
}
