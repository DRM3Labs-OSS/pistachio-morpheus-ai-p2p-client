use crate::error::Result;
use crate::lane::{ClaimResult, LaneGuard};
use crate::logs::{self, LogCategory};
use crate::MorpheusClient;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn claim_lane(
    client: &MorpheusClient,
    model_name: &str,
    model_id: String,
    has_claim: bool,
    claim: Option<&crate::session::claims::Claim>,
    start_time: std::time::Instant,
    source: &str,
    run_id: &Option<String>,
    trace_id: &Option<String>,
) -> Result<(String, LaneGuard)> {
    if has_claim {
        tracing::info!(
            "chat: using claimed session for '{}' (claim={})",
            model_name,
            claim.unwrap().claim_id
        );
        let guard = LaneGuard::new_claimed(&client.lanes, model_id.clone());
        return Ok((model_id, guard));
    }

    let (mid, claim_result) = {
        let result = client.lanes.claim(&model_id).await;
        match &result {
            ClaimResult::Claimed { .. } => (model_id, result),
            ClaimResult::NoOpenLane { .. } => {
                let base = model_name
                    .strip_suffix(":web")
                    .or_else(|| model_name.strip_suffix(":uncensored"))
                    .or_else(|| model_name.strip_suffix(":fast"))
                    .or_else(|| model_name.strip_suffix(":large"));
                if let Some(base_name) = base {
                    let base_id = client.resolve_model_id(base_name).await;
                    if base_id != model_id {
                        let base_result = client.lanes.claim(&base_id).await;
                        if matches!(&base_result, ClaimResult::Claimed { .. }) {
                            tracing::info!(
                                "Resolved '{}' to base model '{}' for lane claim",
                                model_name,
                                base_name
                            );
                            (base_id, base_result)
                        } else {
                            (model_id, result)
                        }
                    } else {
                        (model_id, result)
                    }
                } else {
                    (model_id, result)
                }
            }
        }
    };

    match claim_result {
        ClaimResult::Claimed {
            session_id: _,
            stats,
        } => {
            tracing::debug!(
                "Claimed lane for {} : {}/{} active",
                model_name,
                stats.active,
                stats.max
            );
        }
        ClaimResult::NoOpenLane { error } => {
            tracing::warn!(
                "chat: NO LANE for '{}' (id={}...): {}",
                model_name,
                &mid[..mid.len().min(14)],
                error
            );
            logs::error_with_trace(
                LogCategory::Session,
                format!("No lane available for {}: {}", model_name, error),
                trace_id.clone(),
            )
            .await;
            if let Some(ref health) = client.health_store {
                let _ = health.record(&crate::model_health_store::ModelHealthRecord {
                    id: None,
                    provider: String::new(),
                    model: model_name.to_string(),
                    status: "failed".to_string(),
                    latency_ms: Some(start_time.elapsed().as_millis() as i64),
                    prompt_tokens: None,
                    completion_tokens: None,
                    response: None,
                    error: Some(error.to_string()[..error.to_string().len().min(200)].to_string()),
                    attempts: 0,
                    source: source.to_string(),
                    run_id: run_id.clone(),
                    created_at: String::new(),
                    session_id: None,
                    endpoint: None,
                    stake_ms: None,
                    cooldown_ms: None,
                });
            }
            return Err(error);
        }
    };

    let guard = LaneGuard::new(&client.lanes, mid.clone());
    Ok((mid, guard))
}
