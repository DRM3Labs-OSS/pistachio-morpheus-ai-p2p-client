use crate::error::{Error, Result};
use crate::MorpheusClient;

mod tiers;
use tiers::{
    build_no_session_error, try_tier1_known_endpoint, try_tier2_known_provider, try_tier3_any,
};

#[allow(clippy::too_many_arguments)]
pub(crate) async fn select_session_excluding(
    client: &MorpheusClient,
    model_id: &str,
    model_id_web_hex: &str,
    model_id_base_hex: &str,
    model_name: &str,
    model_name_base: &str,
    request_session_id: Option<&str>,
    excluded_sessions: &std::collections::HashSet<String>,
) -> Result<(String, String, String, String)> {
    let endpoints_snap = client.provider_client.snapshot_endpoints().await;
    let mut inflight_snap = client.inflight.snapshot().await;
    for ex in excluded_sessions {
        inflight_snap.insert(ex.clone());
    }
    let mut pool = client.session_manager.pool_mut().await;

    if let Some(forced_id) = request_session_id {
        let found = pool
            .sessions
            .values_mut()
            .flat_map(|v| v.iter_mut())
            .find(|s| {
                s.id == *forced_id && !s.in_use && !s.is_expired() && !inflight_snap.contains(&s.id)
            });
        if let Some(s) = found {
            s.in_use = true;
            return Ok((
                s.id.clone(),
                s.provider.clone(),
                s.bid_id.clone(),
                s.stake_amount.clone(),
            ));
        }
        if pool
            .sessions
            .values()
            .flatten()
            .any(|s| s.id == *forced_id && inflight_snap.contains(&s.id))
        {
            return Err(Error::sdk(
                "session_busy",
                "Session is currently processing another request",
            ));
        }
        return Err(Error::sdk(
            "no_session",
            format!(
                "No active session for model {}. Open one with: pistachio session open {} --stake 1",
                model_name, model_name
            ),
        ));
    }

    let bucket_keys: Vec<_> = pool.sessions.keys().collect();
    tracing::debug!("Session buckets: {:?}", bucket_keys);

    tracing::info!(
        "chat: looking for session bucket. model_id={}... pool has {} buckets, {} total sessions",
        &model_id[..model_id.len().min(14)],
        pool.sessions.len(),
        pool.sessions.values().map(|v| v.len()).sum::<usize>(),
    );

    let bucket_key = if pool.sessions.contains_key(model_id) {
        Some(model_id.to_string())
    } else if pool.sessions.contains_key(model_id_web_hex) {
        Some(model_id_web_hex.to_string())
    } else if model_name != model_name_base && pool.sessions.contains_key(model_id_base_hex) {
        Some(model_id_base_hex.to_string())
    } else {
        tracing::warn!(
            "chat: no bucket found for model_id={}... (name='{}')",
            &model_id[..model_id.len().min(14)],
            model_name
        );
        None
    };

    let result = try_tier1_known_endpoint(&mut pool, &bucket_key, &endpoints_snap, &inflight_snap);
    let result =
        result.or_else(|| try_tier2_known_provider(&mut pool, &bucket_key, &inflight_snap));
    let result =
        result.or_else(|| try_tier3_any(&mut pool, &bucket_key, &endpoints_snap, &inflight_snap));

    if result.is_none() {
        return Err(build_no_session_error(&pool, &bucket_key, model_name));
    }

    Ok(result.unwrap())
}
