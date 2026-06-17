//! Template CRUD and preferences route handlers.

use std::sync::Arc;

use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::{Extension, Json};

use crate::plan::{PlanManager, PlanTemplate};
use crate::template_store::TemplateStore;
use tokio::sync::RwLock;

pub type PlanState = Arc<RwLock<PlanManager>>;

/// GET /admin/api/templates — all templates (stock + custom) from SQLite
pub async fn list_templates(
    Extension(store): Extension<Arc<TemplateStore>>,
) -> Json<serde_json::Value> {
    let all = store.list_all_templates().unwrap_or_default();
    let stock: Vec<serde_json::Value> = all
        .iter()
        .filter(|(_, is_stock)| *is_stock)
        .map(|(t, _)| {
            let mut v = serde_json::to_value(t).unwrap_or_default();
            v.as_object_mut()
                .map(|o| o.insert("isStock".into(), true.into()));
            v
        })
        .collect();
    let custom: Vec<serde_json::Value> = all
        .iter()
        .filter(|(_, is_stock)| !*is_stock)
        .map(|(t, _)| {
            let mut v = serde_json::to_value(t).unwrap_or_default();
            v.as_object_mut()
                .map(|o| o.insert("isStock".into(), false.into()));
            v
        })
        .collect();
    let active_id = store.get_pref("active_template").ok().flatten();

    Json(serde_json::json!({
        "stock": stock,
        "custom": custom,
        "activeTemplateId": active_id,
    }))
}

/// GET /admin/api/templates/:id — get a single template (stock or custom)
pub async fn get_template(
    Extension(store): Extension<Arc<TemplateStore>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match store.get_template(&id) {
        Ok(Some(tpl)) => {
            let is_stock = store.is_stock(&id).unwrap_or(false);
            let mut v = serde_json::to_value(&tpl).unwrap();
            v.as_object_mut()
                .map(|o| o.insert("isStock".into(), is_stock.into()));
            (StatusCode::OK, Json(v)).into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Template not found"})),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /admin/api/templates — create a custom template
pub async fn create_template(
    Extension(store): Extension<Arc<TemplateStore>>,
    Json(tpl): Json<PlanTemplate>,
) -> impl IntoResponse {
    if tpl.id.is_empty() || tpl.name.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "id and name are required"})),
        )
            .into_response();
    }
    if tpl.targets.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "at least one model target is required"})),
        )
            .into_response();
    }
    if tpl.targets.len() > 30 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "maximum 30 models per template"})),
        )
            .into_response();
    }
    // Check cap: max 25 custom templates
    let existing = store.list_custom_templates().unwrap_or_default();
    if existing.len() >= 25 && !existing.iter().any(|t| t.id == tpl.id) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "maximum 25 custom templates"})),
        )
            .into_response();
    }

    match store.save_template(&tpl, false) {
        Ok(()) => (
            StatusCode::CREATED,
            Json(serde_json::json!({"ok": true, "id": tpl.id})),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// PUT /admin/api/templates/:id — update a custom template (stock templates are read-only)
pub async fn update_template(
    Extension(store): Extension<Arc<TemplateStore>>,
    Path(id): Path<String>,
    Json(mut tpl): Json<PlanTemplate>,
) -> impl IntoResponse {
    // Don't allow editing stock templates — clone instead
    if store.is_stock(&id).unwrap_or(false) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Cannot edit stock templates. Clone it instead."})),
        )
            .into_response();
    }
    if tpl.targets.len() > 30 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "maximum 30 models per template"})),
        )
            .into_response();
    }
    tpl.id = id;
    match store.save_template(&tpl, false) {
        Ok(()) => (
            StatusCode::OK,
            Json(serde_json::json!({"ok": true, "id": tpl.id})),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// DELETE /admin/api/templates/:id — delete a single custom template
pub async fn delete_template(
    Extension(store): Extension<Arc<TemplateStore>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match store.delete_template(&id) {
        Ok(true) => Json(serde_json::json!({"ok": true, "deleted": id})),
        Ok(false) => {
            Json(serde_json::json!({"ok": false, "error": "Not found or is a stock template"}))
        }
        Err(e) => Json(serde_json::json!({"ok": false, "error": e})),
    }
}

/// DELETE /admin/api/templates — delete ALL custom templates + preferences
pub async fn delete_all_templates(
    Extension(store): Extension<Arc<TemplateStore>>,
) -> Json<serde_json::Value> {
    match store.delete_all() {
        Ok(count) => Json(serde_json::json!({"ok": true, "deleted": count})),
        Err(e) => Json(serde_json::json!({"ok": false, "error": e})),
    }
}

/// POST /admin/api/templates/reset — wipe everything, re-seed stock templates
pub async fn reset_templates(
    Extension(store): Extension<Arc<TemplateStore>>,
) -> Json<serde_json::Value> {
    // Stock definitions live in code — used ONLY for seeding/reset
    let stock = PlanManager::get_templates();
    match store.reset_with_stock(&stock) {
        Ok(count) => Json(serde_json::json!({
            "ok": true,
            "seeded": count,
            "message": format!("{} stock templates restored", count),
        })),
        Err(e) => Json(serde_json::json!({"ok": false, "error": e})),
    }
}

pub use super::templates_prefs::{activate_template, get_preferences, set_preferences};
