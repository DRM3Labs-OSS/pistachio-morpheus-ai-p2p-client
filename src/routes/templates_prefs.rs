//! Template activation and preferences route handlers.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};

use crate::plan::{PlanManager, StakePlan};
use crate::template_store::TemplateStore;

use super::templates::PlanState;

/// POST /admin/api/templates/:id/activate — apply template as active plan
pub async fn activate_template(
    Extension(store): Extension<Arc<TemplateStore>>,
    Extension(mgr): Extension<PlanState>,
    Extension(srv_port): Extension<Arc<u16>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    // Find template from store (stock or custom — both live in SQLite now)
    let tpl = match store.get_template(&id) {
        Ok(Some(t)) => t,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({"error": "Template not found"})),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e})),
            )
                .into_response();
        }
    };

    // Save preferences (activating a template also enables the plan)
    let _ = store.set_pref("active_template", &tpl.id);
    let _ = store.set_pref("plan_enabled", "true");

    // Convert to StakePlan and apply
    let plan = StakePlan {
        id: format!("tpl-{}", tpl.id),
        name: tpl.name.clone(),
        targets: tpl.targets,
        mode: tpl.mode,
    };

    {
        let mut m: tokio::sync::RwLockWriteGuard<'_, PlanManager> = mgr.write().await;
        m.set_plan(plan.clone());
    }
    PlanManager::start(*srv_port, Arc::clone(&mgr));

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "ok": true,
            "activated": tpl.id,
            "plan": tpl.name,
        })),
    )
        .into_response()
}

// ── Preferences ──────────────────────────────────────────

/// GET /admin/api/preferences — all preferences
pub async fn get_preferences(
    Extension(store): Extension<Arc<TemplateStore>>,
) -> Json<serde_json::Value> {
    let prefs: Vec<(String, String)> = store.all_prefs().unwrap_or_default();
    let mut map: HashMap<String, String> = prefs.into_iter().collect();
    // Auto-Reclaim is enabled by default on fresh installs.
    map.entry("auto_reclaim".to_string())
        .or_insert_with(|| "true".to_string());
    Json(serde_json::to_value(&map).unwrap_or_default())
}

/// PUT /admin/api/preferences — update preferences
pub async fn set_preferences(
    State(client): State<Arc<crate::MorpheusClient>>,
    Extension(store): Extension<Arc<TemplateStore>>,
    Json(body): Json<HashMap<String, String>>,
) -> Json<serde_json::Value> {
    let allowed = [
        "active_template",
        "auto_restake",
        "auto_reclaim",
        "stake_on_startup",
        "restake_threshold_secs",
        "plan_enabled",
        "excluded_models",
    ];
    let mut updated = Vec::new();
    for (key, value) in &body {
        if !allowed.contains(&key.as_str()) {
            return Json(
                serde_json::json!({"ok": false, "error": format!("Unknown preference: {key}")}),
            );
        }
        if let Err(e) = TemplateStore::set_pref(&store, key, value) {
            return Json(serde_json::json!({"ok": false, "error": e}));
        }
        updated.push(key.clone());

        if key == "auto_reclaim" {
            let enabled = value == "true";
            client.session_manager.set_auto_reclaim(enabled);
            if enabled {
                client.session_manager.set_reclaim_auto();
            }
        }
    }
    Json(serde_json::json!({"ok": true, "updated": updated}))
}
