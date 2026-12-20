//! Session listing handler: GET /admin/api/sessions.
//!
//! Single source of truth: ChainSessionCache enriched snapshot.
//! No stitching from receipts, no pool cross-reference.

use std::sync::Arc;

use axum::extract::State;
use axum::Json;

use crate::MorpheusClient;

pub(super) async fn chain_session_snapshot(
    client: &MorpheusClient,
    deadline: std::time::Duration,
) -> Option<crate::wallet::ChainSessionSnapshot> {
    let snapshot = client.chain_session_cache.snapshot().await;
    let needs_refresh = snapshot
        .as_ref()
        .is_none_or(|s| s.partial && s.active.is_empty() && s.claimable.is_empty());

    if needs_refresh {
        let _ = client.chain_session_cache.refresh(deadline).await;
        client.chain_session_cache.snapshot().await
    } else {
        snapshot
    }
}

/// POST /admin/api/sessions/refresh — force chain cache refresh.
/// Used by the plan tick after creating sessions so the next tick sees them immediately.
pub async fn refresh_sessions(
    State(client): State<Arc<MorpheusClient>>,
) -> Json<serde_json::Value> {
    // A session opened by another process also needs an inference lane.
    if let Err(error) = client.refresh_sessions().await {
        return Json(serde_json::json!({"ok": false, "error": error.to_string()}));
    }
    client.chain_session_cache.invalidate();
    let _ = client
        .chain_session_cache
        .refresh(std::time::Duration::from_secs(15))
        .await;
    Json(serde_json::json!({"ok": true}))
}

/// GET /admin/api/sessions — list active sessions grouped by model.
///
/// Reads entirely from the ChainSessionCache enriched snapshot.
/// No receipt store, no session pool, no stitching.
pub async fn list_sessions(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    if client.config.wallet_address.is_none() {
        return Json(serde_json::json!({
            "sessions": [],
            "total": 0,
            "error": "no wallet configured",
        }));
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let snapshot = chain_session_snapshot(&client, std::time::Duration::from_secs(5)).await;
    let lane_stats = client.lane_stats().await;

    let mut sessions_json = Vec::new();
    let mut total_sessions = 0usize;

    if let Some(ref snap) = snapshot {
        for group in &snap.by_model {
            let active_sessions: Vec<&crate::wallet::chain_cache::EnrichedSession> =
                group.sessions.iter().filter(|s| s.ends_at > now).collect();

            let session_count = active_sessions.len();
            total_sessions += session_count;

            // Try live provider lookup. The chain session's provider address
            // may differ from the marketplace-registered address, so fall back
            // to the enriched snapshot's endpoint (resolved via bid_id at
            // enrichment time) if the direct lookup fails.
            let live_endpoint = client
                .provider_client
                .get_endpoint(&group.provider_address)
                .await
                .or_else(|| {
                    if !group.provider_endpoint.is_empty() {
                        Some(group.provider_endpoint.clone())
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            let live_blocked =
                crate::provider::is_provider_blocked(&live_endpoint) || live_endpoint.is_empty();

            let all_expired = active_sessions.is_empty() && !group.sessions.is_empty();
            let status = if all_expired {
                "expired"
            } else if live_blocked {
                "provider_offline"
            } else {
                "available"
            };

            let earliest_expiry = active_sessions.iter().map(|s| s.ends_at).min().unwrap_or(0);
            let latest_expiry = active_sessions.iter().map(|s| s.ends_at).max().unwrap_or(0);

            let session_details: Vec<serde_json::Value> = group
                .sessions
                .iter()
                .map(|s| {
                    let tcp_trace = crate::tcp_log::query(0, 500, None, None, false, None);
                    let sid_lower = s.id_hex.to_lowercase();
                    let mut tcp_total = 0usize;
                    let mut tcp_errors = 0usize;
                    for entry in &tcp_trace.entries {
                        if entry
                            .session_id
                            .as_ref()
                            .map(|id| id.to_lowercase().contains(&sid_lower))
                            .unwrap_or(false)
                        {
                            tcp_total += 1;
                            if !entry.ok {
                                tcp_errors += 1;
                            }
                        }
                    }
                    serde_json::json!({
                        "sessionId": s.id_hex,
                        "stakeMor": format!("{:.4}", s.stake_mor),
                        "openedAt": s.opened_at,
                        "expiresAt": s.ends_at,
                        "provider": s.provider_address,
                        "providerEndpoint": s.provider_endpoint,
                        "tcpCalls": tcp_total,
                        "tcpErrors": tcp_errors,
                    })
                })
                .collect();

            let in_use = lane_stats
                .by_model
                .get(&group.model_id_hex.to_lowercase())
                .or_else(|| lane_stats.by_model.get(&group.model_id_hex))
                .or_else(|| lane_stats.by_model.get(&group.model_name.to_lowercase()))
                .or_else(|| lane_stats.by_model.get(&group.model_name))
                .map(|st| st.active.min(session_count))
                .unwrap_or(0);
            let lanes_usable = if group.provider_blocked || live_blocked {
                0
            } else {
                session_count.saturating_sub(in_use)
            };

            sessions_json.push(serde_json::json!({
                "model": group.model_name,
                "modelId": group.model_id_hex,
                "sessions": session_count,
                "lanes": session_count,
                "lanesUsable": lanes_usable,
                "lanesInUse": in_use,
                "status": status,
                "provider": group.provider_address,
                "providerEndpoint": if live_endpoint.is_empty() { &group.provider_endpoint } else { &live_endpoint },
                "providerBlocked": live_blocked,
                "totalStakeMor": format!("{:.4}", group.total_stake_mor),
                "stakeAmount": format!("{:.4} MOR", group.total_stake_mor),
                "expiresAt": earliest_expiry,
                "latestExpiresAt": latest_expiry,
                "sessionDetails": session_details,
            }));
        }
    }

    let chain_cache_info = snapshot.as_ref().map(|s| {
        serde_json::json!({
            "active": s.active_count,
            "claimable": s.claimable_count,
            "generation": s.generation,
            "partial": s.partial,
        })
    });

    Json(serde_json::json!({
        "sessions": sessions_json,
        "total": total_sessions,
        "chainReachable": true,
        "chainCache": chain_cache_info,
    }))
}
