//! Renewal of soon-to-expire sessions when all plan targets are already met.
//! Split out of `tick_helpers.rs` to keep each file focused.

use super::manager::{log_action, now_millis, PlanManager, TICK_INTERVAL_MS};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

pub(super) async fn renew_expiring(
    client: &reqwest::Client,
    base: &str,
    manager: &Arc<RwLock<PlanManager>>,
    session_list: &[serde_json::Value],
) {
    let all_met = {
        let mgr = manager.read().await;
        mgr.model_statuses.iter().all(|s| s.delta <= 0)
    };
    if !all_met {
        return;
    }

    let renew_threshold_secs = (TICK_INTERVAL_MS * 2 / 1000) + 60;
    let now_secs = now_millis() / 1000;
    let cutoff = now_secs + renew_threshold_secs;

    let mut renew_groups: HashMap<u64, Vec<(String, String, u64)>> = HashMap::new();
    for entry in session_list {
        let expires = entry["expiresAt"].as_u64().unwrap_or(0);
        if expires > 0 && expires < cutoff {
            let model = entry["model"].as_str().unwrap_or_default().to_string();
            let model_id = entry["modelId"].as_str().unwrap_or_default().to_string();
            // Skip if this model already has a fresh replacement beyond the
            // cutoff (mirror collect_preventive_renewals' model_session_count==0
            // guard). Without it the tick re-stakes the same expiring lane every
            // tick, over-staking 4-5x per lane.
            let has_fresh_replacement = session_list.iter().any(|s| {
                if s["expiresAt"].as_u64().unwrap_or(0) <= cutoff {
                    return false;
                }
                (!model_id.is_empty()
                    && s["modelId"]
                        .as_str()
                        .unwrap_or_default()
                        .eq_ignore_ascii_case(&model_id))
                    || (!model.is_empty()
                        && s["model"]
                            .as_str()
                            .unwrap_or_default()
                            .eq_ignore_ascii_case(&model))
            });
            if has_fresh_replacement {
                continue;
            }
            let target_mor = {
                let mgr = manager.read().await;
                mgr.plan
                    .as_ref()
                    .and_then(|p| {
                        p.targets.iter().find(|t| {
                            t.model_id.to_lowercase() == model_id.to_lowercase()
                                || t.display_name.to_lowercase() == model.to_lowercase()
                        })
                    })
                    .map(|t| t.mor_per_session)
            };
            if let Some(mor) = target_mor {
                let key = (mor * 100.0) as u64;
                renew_groups
                    .entry(key)
                    .or_default()
                    .push((model_id, model, expires));
            }
        }
    }

    for (stake_cents, targets) in &renew_groups {
        let stake = *stake_cents as f64 / 100.0;
        let models: Vec<String> = targets.iter().map(|(id, _, _)| id.clone()).collect();
        for (_, model_name, expires) in targets {
            tracing::info!(
                "Plan: renewing {} (expires in {}s)",
                model_name,
                expires.saturating_sub(now_secs)
            );
        }
        let url = format!("{}/admin/api/sessions/batch", base);
        let body = serde_json::json!({"models": models, "stake": stake});
        match client.post(&url).json(&body).send().await {
            Ok(r) if r.status().is_success() => {
                let data = r.json::<serde_json::Value>().await.unwrap_or_default();
                if let Some(results) = data["results"].as_array() {
                    for result in results {
                        let mid = result["model"].as_str().unwrap_or_default();
                        let dname = targets
                            .iter()
                            .find(|(id, _, _)| id == mid)
                            .map(|(_, d, _)| d.as_str())
                            .unwrap_or(mid);
                        let success = result["success"].as_bool().unwrap_or(false);
                        let tx = result["sessionId"].as_str().map(|s| s.to_string());
                        log_action(
                            manager,
                            "restake",
                            mid,
                            dname,
                            &format!("Opened new lane for {} ({:.1} MOR staked)", dname, stake),
                            Some(stake),
                            success,
                            if success {
                                None
                            } else {
                                result["error"].as_str().map(|s| s.to_string())
                            },
                            tx,
                        )
                        .await;
                    }
                }
            }
            Ok(r) => {
                let body_text = r.text().await.unwrap_or_default();
                for (mid, dname, _) in targets {
                    log_action(
                        manager,
                        "restake",
                        mid,
                        dname,
                        "Renewal batch failed",
                        Some(stake),
                        false,
                        Some(body_text.clone()),
                        None,
                    )
                    .await;
                }
            }
            Err(e) => {
                for (mid, dname, _) in targets {
                    log_action(
                        manager,
                        "restake",
                        mid,
                        dname,
                        "Renewal request failed",
                        Some(stake),
                        false,
                        Some(e.to_string()),
                        None,
                    )
                    .await;
                }
            }
        }
    }
}
