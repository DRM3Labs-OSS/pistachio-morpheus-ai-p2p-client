//! Log streaming and retrieval route handlers.

use axum::response::sse::{Event, Sse};
use axum::Json;
use futures::stream::Stream;
use std::convert::Infallible;

/// GET /admin/ws/logs — WebSocket log stream
pub async fn ws_logs(ws: axum::extract::WebSocketUpgrade) -> impl axum::response::IntoResponse {
    use axum::extract::ws::{Message, WebSocket};

    ws.on_upgrade(|mut socket: WebSocket| async move {
        // Send recent logs first
        let recent = crate::logs::broadcaster().recent_logs().await;
        for entry in recent {
            if let Ok(json) = serde_json::to_string(&entry) {
                if socket.send(Message::Text(json)).await.is_err() {
                    return;
                }
            }
        }

        // Subscribe to new logs
        let mut receiver = crate::logs::broadcaster().subscribe();

        loop {
            tokio::select! {
                result = receiver.recv() => {
                    match result {
                        Ok(entry) => {
                            if let Ok(json) = serde_json::to_string(&entry) {
                                if socket.send(Message::Text(json)).await.is_err() {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                msg = socket.recv() => {
                    match msg {
                        Some(Ok(Message::Close(_))) | None => break,
                        Some(Ok(Message::Ping(data))) => {
                            if socket.send(Message::Pong(data)).await.is_err() {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    })
}

/// Query params for log filtering.
#[derive(serde::Deserialize, Default)]
pub struct LogQuery {
    /// Filter by category (e.g., ?category=inference or ?category=protocol)
    pub category: Option<String>,
    /// Filter by level (e.g., ?level=error)
    pub level: Option<String>,
}

/// GET /admin/api/logs — recent logs (REST)
/// Supports ?category=inference&level=error filtering
pub async fn get_logs(
    axum::extract::Query(query): axum::extract::Query<LogQuery>,
) -> Json<serde_json::Value> {
    let logs = crate::logs::broadcaster().recent_logs().await;

    let filtered: Vec<_> = logs
        .into_iter()
        .filter(|l| {
            if let Some(ref cat) = query.category {
                let cat_str = serde_json::to_value(l.category)
                    .ok()
                    .and_then(|v| v.as_str().map(|s| s.to_string()))
                    .unwrap_or_default();
                if !cat_str.eq_ignore_ascii_case(cat) {
                    return false;
                }
            }
            if let Some(ref lvl) = query.level {
                let lvl_str = serde_json::to_value(l.level)
                    .ok()
                    .and_then(|v| v.as_str().map(|s| s.to_string()))
                    .unwrap_or_default();
                if !lvl_str.eq_ignore_ascii_case(lvl) {
                    return false;
                }
            }
            true
        })
        .collect();

    Json(serde_json::json!({
        "logs": filtered,
        "count": filtered.len(),
    }))
}

/// GET /admin/api/logs/stream — SSE streaming endpoint for terminal use.
///
/// Usage: `curl -N https://host/admin/api/logs/stream`
///
/// Emits one JSON object per line as SSE `data:` events.
/// Supports ?category= and ?level= filters.
/// Sends recent logs first, then streams new ones.
pub async fn stream_logs(
    axum::extract::Query(query): axum::extract::Query<LogQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let filter_category = query.category.clone();
    let filter_level = query.level.clone();

    let stream = async_stream::stream! {
        // Send recent logs first
        let recent = crate::logs::broadcaster()
            .recent_logs()
            .await;
        for entry in recent {
            if !matches_filter(&entry, &filter_category, &filter_level) { continue; }
            if let Ok(json) = serde_json::to_string(&entry) {
                yield Ok(Event::default().data(json));
            }
        }

        // Subscribe and stream new logs
        let mut receiver = crate::logs::broadcaster().subscribe();
        while let Ok(entry) = receiver.recv().await {
            if !matches_filter(&entry, &filter_category, &filter_level) { continue; }
            if let Ok(json) = serde_json::to_string(&entry) {
                yield Ok(Event::default().data(json));
            }
        }
    };

    Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(std::time::Duration::from_secs(15))
            .text("ping"),
    )
}

fn matches_filter(
    entry: &crate::logs::LogEntry,
    category: &Option<String>,
    level: &Option<String>,
) -> bool {
    if let Some(ref cat) = category {
        let cat_str = serde_json::to_value(entry.category)
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_default();
        if !cat_str.eq_ignore_ascii_case(cat) {
            return false;
        }
    }
    if let Some(ref lvl) = level {
        let lvl_str = serde_json::to_value(entry.level)
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_default();
        if !lvl_str.eq_ignore_ascii_case(lvl) {
            return false;
        }
    }
    true
}

/// GET /admin/api/logs/trace/:trace_id — logs filtered by trace ID
pub async fn get_logs_by_trace(
    axum::extract::Path(trace_id): axum::extract::Path<String>,
) -> Json<serde_json::Value> {
    let logs = crate::logs::broadcaster().recent_logs().await;
    let filtered: Vec<_> = logs
        .into_iter()
        .filter(|l| l.trace_id.as_ref().map(|t| t.as_ref()) == Some(trace_id.as_str()))
        .collect();
    Json(serde_json::json!({
        "trace_id": trace_id,
        "logs": filtered,
        "count": filtered.len(),
    }))
}
