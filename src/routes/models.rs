//! Model catalog, pricing, and marketplace route handlers.

use std::sync::Arc;

use crate::template_store::TemplateStore;
use crate::MorpheusClient;
use axum::extract::State;
use axum::{Extension, Json};

/// GET /inference/v1/models, /inference/api/models, /admin/api/models — models with provider info.
///
/// This is the **single authoritative source** for the UI's Models page (v0.11.19).
/// Static metadata comes from the catalog (`StaticModel`); runtime overlay (lanes,
/// provider, status) is computed from chain's active session list.
///
/// The emitted `status` field is the authoritative status enum for UI purposes:
/// - `"available"` — at least one session exists and its provider is reachable
/// - `"provider_offline"` — sessions exist but provider is blocked / unreachable
/// - `"no_session"` — no live session for this model
///
/// Any future "broken" or "degraded" surfacing must extend this enum in-place,
/// not reintroduce a catalog-level `status` field (that path was dead since
/// before v0.11.19 — serde silently dropped it at parse time).
pub async fn models(
    template_store: Option<Extension<Arc<TemplateStore>>>,
    State(client): State<Arc<MorpheusClient>>,
) -> Json<serde_json::Value> {
    let excluded_models: Vec<String> = template_store
        .and_then(|Extension(s)| s.get_pref("excluded_models").ok()?)
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();

    let catalog = client.catalog.read().await;
    let summary = catalog.summary().await;

    // Single source: read session groups from the enriched chain cache snapshot.
    let mut model_info: std::collections::HashMap<String, (usize, String, String, bool)> =
        std::collections::HashMap::new();
    let snapshot = client.chain_session_cache.snapshot().await;
    if let Some(ref snap) = snapshot {
        for g in &snap.by_model {
            let info = (
                g.lane_count,
                g.provider_address.clone(),
                g.provider_endpoint.clone(),
                g.provider_blocked,
            );
            model_info.insert(g.model_name.to_lowercase(), info.clone());
            model_info.insert(g.model_id_hex.clone(), info);
        }
    }

    // Merge session counts and provider info into catalog models
    let models_with_lanes: Vec<serde_json::Value> = summary
        .models
        .iter()
        .map(|m| {
            let mut model_json = serde_json::to_value(m).unwrap_or_default();
            // Try matching by id first, then by display name
            let lookup = model_info
                .get(&m.id)
                .or_else(|| model_info.get(&m.id.to_lowercase()))
                .or_else(|| model_info.get(&m.display_name.to_lowercase()));
            if let Some((count, provider, endpoint, blocked)) = lookup {
                model_json["lanes"] = serde_json::json!(count);
                // Emit the full provider name. Display trimming (e.g. "0x1234…abcd")
                // is a UI concern; the API response keeps the deterministic full
                // value so consumers can match / copy / link.
                model_json["provider"] = serde_json::json!(provider);
                model_json["providerEndpoint"] = serde_json::json!(endpoint);
                model_json["providerBlocked"] = serde_json::json!(blocked);
                model_json["status"] = serde_json::json!(if *blocked {
                    "provider_offline"
                } else {
                    "available"
                });
            } else {
                model_json["lanes"] = serde_json::json!(0);
                model_json["status"] = serde_json::json!("no_session");
            }
            let is_excluded = excluded_models
                .iter()
                .any(|e| e.eq_ignore_ascii_case(&m.id) || e.eq_ignore_ascii_case(&m.display_name));
            model_json["excluded"] = serde_json::json!(is_excluded);
            model_json
        })
        .collect();

    let total_lanes: usize = snapshot.as_ref().map(|s| s.active_count).unwrap_or(0);
    let available_lanes: usize = model_info
        .values()
        .filter(|(_, _, _, blocked)| !blocked)
        .map(|(c, _, _, _)| c)
        .sum();

    let mut json = serde_json::json!({
        "object": "list",
        "data": models_with_lanes,
        "totalSessions": total_lanes,
        "totalLanes": total_lanes,
        "availableLanes": available_lanes,
    });
    crate::provenance::sign_json("admin.models", &mut json);
    Json(json)
}

// `catalog_models` handler deleted in v0.11.19. The UI's single source of
// truth is now `/admin/api/models` (via the `models` handler above), which
// merges static metadata with live chain overlay in one authoritative
// response. See docs/roadmap/shipped/pistachio-v0.11.19-catalog-cleanup.md.

/// GET /admin/catalog/export — export discovered models
pub async fn catalog_export(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let session_stats = client.session_stats().await;
    let model_names = client.model_names.read().await;

    let mut discovered: Vec<serde_json::Value> = Vec::new();

    for (model_id, session_count) in session_stats {
        let display_name = model_names
            .get(&model_id)
            .cloned()
            .unwrap_or_else(|| model_id.clone());

        discovered.push(serde_json::json!({
            "id": display_name,
            "model_id_hex": model_id,
            "sessions": session_count,
            "discovered_at": chrono::Utc::now().to_rfc3339(),
        }));
    }

    discovered.sort_by(|a, b| {
        let a_sessions = a["sessions"].as_u64().unwrap_or(0);
        let b_sessions = b["sessions"].as_u64().unwrap_or(0);
        b_sessions.cmp(&a_sessions)
    });

    Json(serde_json::json!({
        "export_version": "1.0",
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "total_models": discovered.len(),
        "models": discovered,
        "_instructions": "Copy this to update model-catalog/catalogs/morpheus-models.json"
    }))
}

/// GET /admin/api/pricing — model pricing from bids
pub async fn get_pricing(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let session_pool = client.session_manager.pool().await;

    let mut pricing: std::collections::HashMap<String, (u128, usize)> =
        std::collections::HashMap::new();

    for (model_id, sessions) in session_pool.sessions.iter() {
        for session in sessions.iter().filter(|s| !s.is_expired()) {
            let price: u128 = session.price_per_second.parse().unwrap_or(0);
            let entry = pricing.entry(model_id.clone()).or_insert((0, 0));
            entry.0 += price;
            entry.1 += 1;
        }
    }

    let names_snap = client.model_names.read().await;
    let mut models: Vec<serde_json::Value> = pricing
        .into_iter()
        .map(|(model_id, (total_price, count))| {
            let avg_price = if count > 0 {
                total_price / count as u128
            } else {
                0
            };
            let price_mor_per_day = (avg_price as f64 * 86400.0) / 1e18;
            let price_mor_per_week = (avg_price as f64 * 604800.0) / 1e18;

            let model_name = names_snap
                .get(&model_id)
                .cloned()
                .unwrap_or_else(|| model_id.clone());
            let display_name = if model_name.starts_with("0x") && model_name.len() > 20 {
                format!("{}...", &model_name[..12])
            } else {
                model_name
            };

            serde_json::json!({
                "modelId": model_id,
                "model": display_name,
                "sessions": count,
                "pricePerSecondWei": avg_price.to_string(),
                "priceMorPerDay": format!("{:.6}", price_mor_per_day),
                "priceMorPerWeek": format!("{:.4}", price_mor_per_week),
            })
        })
        .collect();

    models.sort_by(|a, b| {
        let a_price: f64 = a["priceMorPerDay"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        let b_price: f64 = b["priceMorPerDay"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        b_price
            .partial_cmp(&a_price)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Json(serde_json::json!({
        "models": models,
        "total": session_pool.total(),
        "lastUpdated": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    }))
}

/// GET /admin/api/marketplace — all providers with their bids
pub async fn get_marketplace(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let data = client.marketplace.get().await;
    Json(data.to_json())
}

/// POST /admin/api/marketplace/refresh — trigger manual hard-refresh.
///
/// Workstream B: uses the cache-busting snapshot reload path so the CDN
/// edge cache is bypassed (adds `?t=<unix_ms>` to the pointer URL).
/// Spawned in the background so the UI stays responsive.
pub async fn refresh_marketplace(
    State(client): State<Arc<MorpheusClient>>,
) -> Json<serde_json::Value> {
    let mkt = std::sync::Arc::clone(&client.marketplace);
    tokio::spawn(async move {
        if let Err(e) = mkt.hard_refresh().await {
            tracing::warn!("Marketplace hard-refresh failed: {}", e);
        }
    });
    Json(serde_json::json!({
        "status": "refresh_started",
        "message": "Marketplace snapshot hard-refresh started in background",
    }))
}
