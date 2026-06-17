//! MOR-RPC TCP log routes.

use axum::extract::{Path, Query};
use axum::response::Json;
use serde::Deserialize;

use crate::tcp_log;

#[derive(Deserialize)]
pub struct TcpLogQuery {
    pub offset: Option<usize>,
    pub limit: Option<usize>,
    pub method: Option<String>,
    pub endpoint: Option<String>,
    pub errors_only: Option<bool>,
    pub error_class: Option<String>,
    pub session_id: Option<String>,
}

pub async fn get_tcp_log(Query(q): Query<TcpLogQuery>) -> Json<serde_json::Value> {
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(50).min(200);

    if let Some(sid) = &q.session_id {
        return get_tcp_session_trace(Path(sid.clone())).await;
    }

    let page = tcp_log::query(
        offset,
        limit,
        q.method.as_deref(),
        q.endpoint.as_deref(),
        q.errors_only.unwrap_or(false),
        q.error_class.as_deref(),
    );

    Json(serde_json::to_value(page).unwrap_or_default())
}

pub async fn get_tcp_stats() -> Json<serde_json::Value> {
    let stats = tcp_log::provider_stats();
    Json(serde_json::to_value(stats).unwrap_or_default())
}

pub async fn get_tcp_session_trace(Path(session_id): Path<String>) -> Json<serde_json::Value> {
    let page = tcp_log::query(0, 500, None, None, false, None);

    let normalized = session_id.to_lowercase();
    let entries: Vec<_> = page
        .entries
        .into_iter()
        .filter(|e| {
            e.session_id
                .as_ref()
                .map(|s| s.to_lowercase().contains(&normalized))
                .unwrap_or(false)
        })
        .collect();

    let total = entries.len();
    Json(serde_json::json!({
        "session_id": session_id,
        "entries": entries,
        "total": total,
    }))
}
