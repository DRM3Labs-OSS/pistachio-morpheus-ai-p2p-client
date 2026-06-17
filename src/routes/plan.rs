//! Plan management route handlers.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::plan::{PlanManager, StakePlan};
use axum::extract::Query;
use axum::{Extension, Json};
use tokio::sync::RwLock;

pub type PlanState = Arc<RwLock<PlanManager>>;

// 2026-04-27: Newtype so axum Extension can distinguish this from other Arc<AtomicBool>.
// Controls both plan manager ticks AND background refresh preventive restake.
// When false, NO staking of any kind happens. Stopped means stopped.
#[derive(Clone)]
pub struct RestakeGate(pub Arc<AtomicBool>);

use crate::session::manager::ReclaimMode;
use std::sync::atomic::AtomicU8;

#[derive(Clone)]
pub struct ReclaimModeGate(pub Arc<AtomicU8>);

/// GET /api/reclaim/status — current reclaim mode
pub async fn reclaim_status(
    Extension(gate): Extension<ReclaimModeGate>,
) -> Json<serde_json::Value> {
    let mode = gate.0.load(Ordering::SeqCst);
    Json(serde_json::json!({
        "mode": if mode == ReclaimMode::Auto as u8 { "auto" } else { "manual" },
    }))
}

/// POST /api/reclaim/auto — switch to auto-reclaim (disables manual)
pub async fn reclaim_set_auto(
    Extension(gate): Extension<ReclaimModeGate>,
) -> Json<serde_json::Value> {
    gate.0.store(ReclaimMode::Auto as u8, Ordering::SeqCst);
    tracing::info!("Reclaim mode set to Auto via API");
    Json(serde_json::json!({ "ok": true, "mode": "auto" }))
}

/// POST /api/reclaim/manual — switch to manual reclaim (disables auto)
pub async fn reclaim_set_manual(
    Extension(gate): Extension<ReclaimModeGate>,
) -> Json<serde_json::Value> {
    gate.0.store(ReclaimMode::Manual as u8, Ordering::SeqCst);
    tracing::info!("Reclaim mode set to Manual via API");
    Json(serde_json::json!({ "ok": true, "mode": "manual" }))
}

/// GET /api/plan — current plan status snapshot
pub async fn get_plan_status(Extension(mgr): Extension<PlanState>) -> Json<serde_json::Value> {
    let m = mgr.read().await;
    let status = m.get_status();
    let mut json = serde_json::to_value(&status).unwrap_or_default();
    // Inject machine coordination metadata
    let machine_id = std::env::var("FLY_MACHINE_ID").unwrap_or_default();
    let is_primary = if let Ok(primary_id) = std::env::var("PLAN_PRIMARY_MACHINE") {
        machine_id == primary_id
    } else {
        std::env::var("PLAN_PRIMARY")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(true)
    };
    if let Some(obj) = json.as_object_mut() {
        obj.insert("isPlanPrimary".to_string(), serde_json::json!(is_primary));
        obj.insert("machineId".to_string(), serde_json::json!(machine_id));
        if !is_primary {
            if let Some(plan) = obj.get("plan") {
                if !plan.is_null() {
                    obj.insert("state".to_string(), serde_json::json!("running"));
                }
            }
        }
    }
    Json(json)
}

/// POST /api/plan — set or replace the active plan
pub async fn set_plan(
    Extension(mgr): Extension<PlanState>,
    Json(plan): Json<StakePlan>,
) -> Json<serde_json::Value> {
    let mut m = mgr.write().await;
    m.set_plan(plan.clone());
    Json(serde_json::json!({
        "ok": true,
        "plan": plan.name,
    }))
}

/// POST /api/plan/start — start the plan manager tick loop
pub async fn start_plan(
    Extension(mgr): Extension<PlanState>,
    Extension(srv_port): Extension<Arc<u16>>,
    Extension(store): Extension<Arc<crate::template_store::TemplateStore>>,
    Extension(gate): Extension<RestakeGate>,
) -> Json<serde_json::Value> {
    let _ = store.set_pref("plan_enabled", "true");
    // 2026-04-27: Enable BOTH the plan manager ticks AND background refresh restake.
    gate.0.store(true, Ordering::SeqCst);
    PlanManager::start(*srv_port, Arc::clone(&mgr));
    Json(serde_json::json!({ "ok": true, "state": "running" }))
}

/// POST /api/plan/stop — stop the plan manager
pub async fn stop_plan(
    Extension(mgr): Extension<PlanState>,
    Extension(store): Extension<Arc<crate::template_store::TemplateStore>>,
    Extension(gate): Extension<RestakeGate>,
) -> Json<serde_json::Value> {
    let _ = store.set_pref("plan_enabled", "false");
    let _ = store.set_pref("active_template", "");
    // 2026-04-27: Disable BOTH the plan manager ticks AND background refresh restake.
    // Without this, the background refresh's preventive restake would keep opening
    // sessions even though the plan is "stopped". This bug caused 200 MOR to be
    // re-staked seconds after manual recovery on 2026-04-27.
    gate.0.store(false, Ordering::SeqCst);
    let mut m = mgr.write().await;
    m.stop();
    Json(serde_json::json!({ "ok": true, "state": "idle" }))
}

/// GET /api/plan/templates — built-in plan templates
pub async fn get_plan_templates() -> Json<serde_json::Value> {
    let templates = PlanManager::get_templates();
    Json(serde_json::to_value(&templates).unwrap_or_default())
}

/// GET /api/plan/log — plan manager log entries
pub async fn get_plan_log(
    Extension(mgr): Extension<PlanState>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<serde_json::Value> {
    let limit: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let m = mgr.read().await;
    let entries = m.get_log(limit);
    Json(serde_json::json!({
        "entries": entries,
        "count": entries.len(),
    }))
}
