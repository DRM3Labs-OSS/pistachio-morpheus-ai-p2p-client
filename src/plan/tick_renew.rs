//! Renewal of soon-to-expire sessions when all plan targets are already met.
//! Split out of `tick_helpers.rs` to keep each file focused.

use super::manager::{log_action, now_millis, PlanManager, TICK_INTERVAL_MS};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Default pre-warm lead time before lane expiry (10 minutes) so active
/// Claude Code / multi-agent traffic never hits a cold gap during rotation.
const DEFAULT_PREWARM_SECS: u64 = 600;

pub(super) fn prewarm_threshold_secs() -> u64 {
    let min_window = (TICK_INTERVAL_MS * 2 / 1000) + 60;
    std::env::var("PISTACHIO_PREWARM_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(|v| v.max(min_window))
        .unwrap_or(DEFAULT_PREWARM_SECS.max(min_window))
}

/// Select expiring sessions that need zero-gap pre-warm replacements.
/// Counts expiring lanes vs already-fresh lanes per model so multi-lane models
/// pre-warm cleanly without over-staking.
pub(super) fn collect_prewarm_targets(
    session_list: &[serde_json::Value],
    target_mor_lookup: impl Fn(&str, &str) -> Option<(usize, f64)>,
    now_secs: u64,
    threshold_secs: u64,
) -> HashMap<u64, Vec<(String, String, u64)>> {
    let cutoff = now_secs + threshold_secs;
    let mut fresh_counts: HashMap<String, usize> = HashMap::new();
    let mut expiring_by_model: HashMap<String, Vec<(String, String, u64)>> = HashMap::new();

    for entry in session_list {
        let expires = entry["expiresAt"].as_u64().unwrap_or(0);
        if expires <= now_secs {
            continue;
        }
        let model = entry["model"].as_str().unwrap_or_default().to_string();
        let model_id = entry["modelId"].as_str().unwrap_or_default().to_string();
        let key = if !model_id.is_empty() {
            model_id.to_lowercase()
        } else {
            model.to_lowercase()
        };
        if key.is_empty() {
            continue;
        }
        if expires > cutoff {
            *fresh_counts.entry(key).or_insert(0) += 1;
        } else {
            expiring_by_model
                .entry(key)
                .or_default()
                .push((model_id, model, expires));
        }
    }

    let mut renew_groups: HashMap<u64, Vec<(String, String, u64)>> = HashMap::new();
    for (key, mut expiring) in expiring_by_model {
        let Some((sample_id, sample_name, _)) = expiring.first().cloned() else {
            continue;
        };
        let Some((target_lanes, mor)) = target_mor_lookup(&sample_id, &sample_name) else {
            continue;
        };
        let already_fresh = fresh_counts.get(&key).copied().unwrap_or(0);
        // Only open as many pre-warm lanes as needed to keep `target_lanes` fresh
        // once the expiring lanes roll off.
        let needed = target_lanes
            .saturating_sub(already_fresh)
            .min(expiring.len());
        if needed == 0 {
            continue;
        }
        expiring.sort_by_key(|(_, _, exp)| *exp);
        let stake_cents = (mor * 100.0) as u64;
        for item in expiring.into_iter().take(needed) {
            renew_groups.entry(stake_cents).or_default().push(item);
        }
    }
    renew_groups
}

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

    let renew_threshold_secs = prewarm_threshold_secs();
    let now_secs = now_millis() / 1000;

    let plan_targets: Vec<(String, String, usize, f64)> = {
        let mgr = manager.read().await;
        let Some(ref plan) = mgr.plan else {
            return;
        };
        plan.targets
            .iter()
            .map(|t| {
                let target_lanes = mgr
                    .model_statuses
                    .iter()
                    .find(|s| {
                        s.model_id.eq_ignore_ascii_case(&t.model_id)
                            || s.display_name.eq_ignore_ascii_case(&t.display_name)
                    })
                    .map(|s| (s.target_sessions as usize).max(1))
                    .unwrap_or(1usize);
                (
                    t.model_id.to_lowercase(),
                    t.display_name.to_lowercase(),
                    target_lanes,
                    t.mor_per_session,
                )
            })
            .collect()
    };

    let renew_groups = collect_prewarm_targets(
        session_list,
        |model_id, model_name| {
            let mid = model_id.to_lowercase();
            let mname = model_name.to_lowercase();
            plan_targets
                .iter()
                .find(|(tid, tname, _, _)| tid == &mid || tname == &mname)
                .map(|(_, _, lanes, mor)| (*lanes, *mor))
        },
        now_secs,
        renew_threshold_secs,
    );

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

#[cfg(test)]
mod tests {
    use super::collect_prewarm_targets;

    #[test]
    fn prewarms_only_needed_lanes_for_multi_lane_model_without_overstaking() {
        let now = 10_000;
        let threshold = 600;
        let sessions = vec![
            // Two expiring lanes within 10m window
            serde_json::json!({ "modelId": "0xaaa", "model": "deepseek-v4-flash", "expiresAt": now + 180 }),
            serde_json::json!({ "modelId": "0xaaa", "model": "deepseek-v4-flash", "expiresAt": now + 300 }),
            // One fresh replacement already open beyond 10m window
            serde_json::json!({ "modelId": "0xaaa", "model": "deepseek-v4-flash", "expiresAt": now + 3600 }),
        ];

        // Target is 2 lanes; 1 is already fresh, so exactly 1 replacement should be pre-warmed.
        let groups = collect_prewarm_targets(&sessions, |_, _| Some((2, 3.0)), now, threshold);
        let list = groups.get(&300).expect("3.00 MOR bucket");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].2, now + 180);

        // If 2 are already fresh, 0 replacements should be opened.
        let mut sessions_full = sessions;
        sessions_full.push(serde_json::json!({
            "modelId": "0xaaa",
            "model": "deepseek-v4-flash",
            "expiresAt": now + 4200
        }));
        let none = collect_prewarm_targets(&sessions_full, |_, _| Some((2, 3.0)), now, threshold);
        assert!(none.is_empty());
    }
}
