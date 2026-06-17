use super::manager::{log_action, PlanManager};
use super::staking_helpers::stake_batch_group;
use super::staking_provider::create_provider_targeted;
use super::types::*;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

pub(crate) async fn create_missing(
    client: &reqwest::Client,
    base: &str,
    manager: &Arc<RwLock<PlanManager>>,
    models_under: Vec<(PlanModelTarget, i32)>,
) {
    if models_under.is_empty() {
        return;
    }

    let wallet_resp = client
        .get(format!("{}/admin/api/wallet", base))
        .send()
        .await;
    let free_mor: f64 = if let Ok(resp) = wallet_resp {
        if let Ok(data) = resp.json::<serde_json::Value>().await {
            data["mor"]
                .as_str()
                .unwrap_or("0")
                .parse::<f64>()
                .unwrap_or(0.0)
        } else {
            0.0
        }
    } else {
        0.0
    };

    if free_mor <= 0.0 {
        tracing::debug!("Plan: no MOR available, waiting for funds");
        return;
    }

    let mut remaining_mor = free_mor;
    let mut batch_groups: HashMap<u64, Vec<(String, String)>> = HashMap::new();
    let mut provider_targeted: Vec<(String, String, f64, String, Option<String>)> = Vec::new();
    let mut skipped_budget: Vec<(String, f64, f64)> = Vec::new();

    let mut candidates: Vec<(PlanModelTarget, i32, u32)> = Vec::new();
    for (target, delta) in &models_under {
        let backed_off = {
            let mgr = manager.read().await;
            mgr.is_backed_off(&target.model_id)
        };
        if backed_off {
            tracing::debug!("Plan: skipping {} — in backoff", target.display_name);
            continue;
        }
        let actual = (target.target_sessions as i32 - delta) as u32;
        candidates.push((target.clone(), *delta, actual));
    }

    loop {
        candidates.retain(|(_, d, _)| *d > 0);
        if candidates.is_empty() {
            break;
        }

        candidates.sort_by(|(a, _, a_actual), (b, _, b_actual)| {
            let a_ratio = *a_actual as f64 / a.target_sessions.max(1) as f64;
            let b_ratio = *b_actual as f64 / b.target_sessions.max(1) as f64;
            a_ratio
                .partial_cmp(&b_ratio)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.priority.cmp(&b.priority))
        });

        let (ref target, ref mut delta, ref mut actual) = candidates[0];
        if remaining_mor < target.mor_per_session {
            for (t, d, _) in &candidates {
                if *d > 0 {
                    skipped_budget.push((t.display_name.clone(), t.mor_per_session, remaining_mor));
                }
            }
            break;
        }
        remaining_mor -= target.mor_per_session;
        *delta -= 1;
        *actual += 1;
        if let Some(ref prov) = target.provider {
            provider_targeted.push((
                target.model_id.clone(),
                target.display_name.clone(),
                target.mor_per_session,
                prov.clone(),
                target.provider_endpoint.clone(),
            ));
        } else {
            let key = (target.mor_per_session * 100.0) as u64;
            batch_groups
                .entry(key)
                .or_default()
                .push((target.model_id.clone(), target.display_name.clone()));
        }
    }

    for (name, needed, avail) in &skipped_budget {
        let msg = format!(
            "Waiting for MOR. {} needs {:.1} MOR, {:.1} available.",
            name, needed, avail
        );
        log_action(
            manager,
            "info",
            "",
            name,
            &msg,
            Some(*needed),
            true,
            None,
            None,
        )
        .await;
    }

    let total_models: usize =
        batch_groups.values().map(|v| v.len()).sum::<usize>() + provider_targeted.len();
    if total_models == 0 {
        return;
    }

    if free_mor - remaining_mor
        < batch_groups.values().map(|v| v.len()).sum::<usize>() as f64 * 0.01
    {
        let total_needed = free_mor - remaining_mor;
        let msg = format!(
            "Partial funding: need {:.4} MOR, have {:.4}. Creating what we can.",
            total_needed, free_mor
        );
        tracing::info!("Plan: {}", msg);
        log_action(manager, "info", "", "", &msg, None, true, None, None).await;
    }

    let mut provider_endpoints: HashMap<String, String> = HashMap::new();
    if let Ok(resp) = client
        .get(format!("{}/admin/api/marketplace", base))
        .send()
        .await
    {
        if let Ok(data) = resp.json::<serde_json::Value>().await {
            if let Some(providers) = data["providers"].as_array() {
                for p in providers {
                    let ep = p["endpoint"].as_str().unwrap_or_default();
                    if let Some(bids) = p["bids"].as_array() {
                        for b in bids {
                            let model = b["model"].as_str().unwrap_or_default().to_lowercase();
                            if !model.is_empty() && !ep.is_empty() {
                                provider_endpoints.insert(model, ep.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    for (stake_cents, targets) in &batch_groups {
        let stake = *stake_cents as f64 / 100.0;
        stake_batch_group(client, base, manager, stake, targets, &provider_endpoints).await;
    }

    create_provider_targeted(client, base, manager, &provider_targeted).await;
}
