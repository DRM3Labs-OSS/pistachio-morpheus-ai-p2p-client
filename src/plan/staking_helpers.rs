//! Helpers for `create_missing`: per-batch staking and provider TCP preflight.
//! Provider-targeted creation lives in `staking_provider`. Split out of
//! `staking.rs` so each file stays focused.

use super::manager::{log_action, PlanManager};
use crate::model::strip_capability_suffix;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Stakes one batch group (all targets sharing a stake amount): TCP-preflights
/// the providers, posts the batch, and logs per-model success/failure.
pub(super) async fn stake_batch_group(
    client: &reqwest::Client,
    base: &str,
    manager: &Arc<RwLock<PlanManager>>,
    stake: f64,
    targets: &[(String, String)],
    provider_endpoints: &HashMap<String, String>,
) {
    let healthy_targets = preflight_tcp_probe(manager, targets, provider_endpoints).await;

    if healthy_targets.is_empty() {
        tracing::warn!(
            category = "plan",
            "All providers in this batch are unreachable. Skipping."
        );
        return;
    }

    let models: Vec<String> = healthy_targets.iter().map(|(id, _)| id.clone()).collect();
    let display_map: HashMap<&str, &str> = healthy_targets
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str()))
        .collect();

    tracing::info!(
        "Plan: batch staking {} models at {:.1} MOR each ({} skipped, providers down)",
        models.len(),
        stake,
        targets.len() - healthy_targets.len()
    );

    let url = format!("{}/admin/api/sessions/batch", base);
    let body = serde_json::json!({
        "models": models,
        "stake": stake,
    });
    let resp = client.post(&url).json(&body).send().await;
    match resp {
        Ok(r) if r.status().is_success() => {
            let data = r.json::<serde_json::Value>().await.unwrap_or_default();
            let staked = data["staked"].as_u64().unwrap_or(0);
            let failed = data["failed"].as_u64().unwrap_or(0);
            let total_ms = data["totalMs"].as_u64().unwrap_or(0);

            tracing::info!(
                "Plan: batch complete — {} staked, {} failed in {}ms",
                staked,
                failed,
                total_ms
            );

            if let Some(results) = data["results"].as_array() {
                for result in results {
                    let model_id = result["model"].as_str().unwrap_or_default();
                    let display = display_map.get(model_id).copied().unwrap_or(model_id);
                    let success = result["success"].as_bool().unwrap_or(false);

                    if success {
                        let tx = result["sessionId"].as_str().map(|s| s.to_string());
                        let ms = result["stakeMs"].as_u64().unwrap_or(0);
                        let msg = format!(
                            "Created session for {} ({:.1} MOR, {}ms)",
                            display, stake, ms
                        );
                        tracing::info!("Plan: {}", msg);
                        log_action(
                            manager,
                            "stake",
                            model_id,
                            display,
                            &msg,
                            Some(stake),
                            true,
                            None,
                            tx,
                        )
                        .await;
                        {
                            let mut m = manager.write().await;
                            m.clear_failure(model_id);
                        }
                    } else {
                        let err = result["error"].as_str().unwrap_or("unknown").to_string();
                        let msg = format!("Failed to create session for {}", display);
                        tracing::warn!("Plan: {} — {}", msg, err);
                        log_action(
                            manager,
                            "error",
                            model_id,
                            display,
                            &msg,
                            Some(stake),
                            false,
                            Some(err),
                            None,
                        )
                        .await;
                        {
                            let mut m = manager.write().await;
                            m.record_failure(model_id);
                        }
                    }
                }
            }
        }
        Ok(r) => {
            let status = r.status();
            let body_text = r.text().await.unwrap_or_default();
            let msg = format!("Batch stake failed (HTTP {})", status);
            tracing::warn!("Plan: {} — {}", msg, body_text);
            for (model_id, display) in targets {
                log_action(
                    manager,
                    "error",
                    model_id,
                    display,
                    &msg,
                    Some(stake),
                    false,
                    Some(body_text.clone()),
                    None,
                )
                .await;
                {
                    let mut m = manager.write().await;
                    m.record_failure(model_id);
                }
            }
        }
        Err(e) => {
            let msg = format!("Batch request failed: {}", e);
            tracing::error!("Plan: {}", msg);
            for (model_id, display) in targets {
                log_action(
                    manager,
                    "error",
                    model_id,
                    display,
                    &msg,
                    Some(stake),
                    false,
                    Some(e.to_string()),
                    None,
                )
                .await;
                {
                    let mut m = manager.write().await;
                    m.record_failure(model_id);
                }
            }
        }
    }
}

async fn preflight_tcp_probe(
    manager: &Arc<RwLock<PlanManager>>,
    targets: &[(String, String)],
    provider_endpoints: &HashMap<String, String>,
) -> Vec<(String, String)> {
    let mut healthy: Vec<(String, String)> = Vec::new();
    for (id, name) in targets {
        let key = id.to_lowercase();
        let base = strip_capability_suffix(&key).to_lowercase();
        let ep_opt = provider_endpoints.get(&key).or_else(|| {
            if base != key {
                provider_endpoints.get(&base)
            } else {
                None
            }
        });
        if let Some(ep) = ep_opt {
            let addr = ep
                .trim_start_matches("http://")
                .trim_start_matches("https://")
                .trim_end_matches('/');
            match tokio::time::timeout(
                std::time::Duration::from_secs(5),
                tokio::net::TcpStream::connect(addr),
            )
            .await
            {
                Ok(Ok(_)) => {
                    healthy.push((id.clone(), name.clone()));
                }
                _ => {
                    tracing::warn!(
                        category = "plan",
                        "Skipping {} (provider at {} not responding)",
                        name,
                        addr
                    );
                    log_action(
                        manager,
                        "skip",
                        id,
                        name,
                        &format!("Skipped {} (provider not responding)", name),
                        None,
                        false,
                        Some(format!("Provider {} unreachable", addr)),
                        None,
                    )
                    .await;
                }
            }
        } else {
            tracing::warn!(
                category = "plan",
                "Skipping {} (no provider endpoint found in marketplace)",
                name,
            );
            log_action(
                manager,
                "skip",
                id,
                name,
                &format!("Skipped {} (no provider endpoint in marketplace)", name),
                None,
                false,
                Some("No provider registered for this model".into()),
                None,
            )
            .await;
        }
    }
    healthy
}
