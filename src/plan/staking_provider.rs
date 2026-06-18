//! Provider-targeted single-session creation. Split out of `staking_helpers.rs`
//! so each file stays under the size budget.

use super::manager::{log_action, PlanManager};
use std::sync::Arc;
use tokio::sync::RwLock;

pub(super) async fn create_provider_targeted(
    client: &reqwest::Client,
    base: &str,
    manager: &Arc<RwLock<PlanManager>>,
    provider_targeted: &[(String, String, f64, String, Option<String>)],
) {
    if provider_targeted.is_empty() {
        return;
    }
    tracing::info!(
        "Plan: creating {} provider-targeted session(s) individually",
        provider_targeted.len()
    );
    for (model_id, display_name, stake, provider, _provider_endpoint) in provider_targeted {
        let url = format!("{}/admin/api/sessions", base);
        let body = serde_json::json!({
            "model": model_id,
            "stake": stake,
            "provider": provider,
        });
        let resp = client.post(&url).json(&body).send().await;
        match resp {
            Ok(r) if r.status().is_success() => {
                let data = r.json::<serde_json::Value>().await.unwrap_or_default();
                let tx = data["txHash"].as_str().map(|s| s.to_string());
                let msg = format!(
                    "Created session for {} ({:.1} MOR, provider {})",
                    display_name, stake, provider
                );
                tracing::info!("Plan: {}", msg);
                log_action(
                    manager,
                    "stake",
                    model_id,
                    display_name,
                    &msg,
                    Some(*stake),
                    true,
                    None,
                    tx,
                )
                .await;
                {
                    let mut m = manager.write().await;
                    m.clear_failure(model_id);
                }
            }
            Ok(r) => {
                let status = r.status();
                let body_text = r.text().await.unwrap_or_default();
                let msg = format!(
                    "Failed to create session for {} (HTTP {})",
                    display_name, status
                );
                tracing::warn!("Plan: {} — {}", msg, body_text);
                log_action(
                    manager,
                    "error",
                    model_id,
                    display_name,
                    &msg,
                    Some(*stake),
                    false,
                    Some(body_text),
                    None,
                )
                .await;
                {
                    let mut m = manager.write().await;
                    m.record_failure(model_id);
                }
            }
            Err(e) => {
                let msg = format!("Failed to create session for {}: {}", display_name, e);
                tracing::error!("Plan: {}", msg);
                log_action(
                    manager,
                    "error",
                    model_id,
                    display_name,
                    &msg,
                    Some(*stake),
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
