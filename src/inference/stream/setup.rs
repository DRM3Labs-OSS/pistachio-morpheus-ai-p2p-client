//! Lane-claim resolution (with capability-suffix fallback) for streaming.

use crate::lane::ClaimResult;
use crate::MorpheusClient;

/// Claim an open lane for `model_id`, falling back to the base model name when
/// the suffixed variant has no open lane. Returns the resolved model id and the
/// claim result.
pub(super) async fn claim_lane_with_fallback(
    client: &MorpheusClient,
    model_name: &str,
    model_id: String,
) -> (String, ClaimResult) {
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
                            "Resolved '{}' to base model '{}' for lane claim (stream)",
                            model_name,
                            base_name
                        );
                        return (base_id, base_result);
                    }
                }
            }
            (model_id, result)
        }
    }
}
