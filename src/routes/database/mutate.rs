//! Mutating database endpoints: purge, table clear, and session-cache rebuild.

use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;

use super::{db_path, ALLOWED_TABLES};

/// DELETE /admin/api/database
///
/// Full purge: deletes pistachio.db. Requires server restart to recreate.
pub async fn purge() -> impl IntoResponse {
    let path = db_path();
    if !path.exists() {
        return Json(serde_json::json!({
            "purged": false,
            "message": "Database file not found.",
        }))
        .into_response();
    }

    // Also remove WAL and SHM files if present
    let wal = path.with_extension("db-wal");
    let shm = path.with_extension("db-shm");

    if let Err(e) = std::fs::remove_file(&path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("delete failed: {e}") })),
        )
            .into_response();
    }
    let _ = std::fs::remove_file(wal);
    let _ = std::fs::remove_file(shm);

    Json(serde_json::json!({
        "purged": true,
        "message": "Database purged. Restart server to recreate.",
    }))
    .into_response()
}

/// DELETE /admin/api/database/tables/:name
///
/// Clears all rows from a specific table. Table name is validated against
/// a whitelist to prevent injection.
pub async fn clear_table(Path(table_name): Path<String>) -> impl IntoResponse {
    if !ALLOWED_TABLES.contains(&table_name.as_str()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("Table '{}' is not in the allowed list: {:?}", table_name, ALLOWED_TABLES),
            })),
        )
            .into_response();
    }

    let path = db_path();
    if !path.exists() {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "pistachio.db not found" })),
        )
            .into_response();
    }

    let conn = match rusqlite::Connection::open(&path) {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("open: {e}") })),
            )
                .into_response();
        }
    };

    // Count rows before delete
    let count: i64 = conn
        .query_row(
            &format!("SELECT COUNT(*) FROM [{}]", table_name),
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if let Err(e) = conn.execute(&format!("DELETE FROM [{}]", table_name), []) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("delete failed: {e}") })),
        )
            .into_response();
    }

    Json(serde_json::json!({
        "cleared": true,
        "table": table_name,
        "rowsDeleted": count,
    }))
    .into_response()
}

/// POST /admin/api/database/rebuild-session-cache
///
/// Wipes the known-closed session cache file so the next chain enumeration
/// re-scans all sessions from chain. Invalidates the chain session cache
/// to trigger an immediate re-refresh.
pub async fn rebuild_session_cache(
    axum::extract::State(client): axum::extract::State<std::sync::Arc<crate::MorpheusClient>>,
) -> impl IntoResponse {
    // Delete the known-closed JSON file
    let _ = std::fs::remove_file(".known_closed_sessions.json");
    let _ = std::fs::remove_file(".closed_sessions.json");

    // Clear the in-memory known_closed set and invalidate the cache
    client.chain_session_cache.invalidate();

    // Trigger immediate re-refresh in background
    let cache = std::sync::Arc::clone(&client.chain_session_cache);
    tokio::spawn(async move {
        cache.refresh(std::time::Duration::from_secs(120)).await;
    });

    Json(serde_json::json!({
        "ok": true,
        "message": "Session cache rebuild started. Full chain re-enumeration in progress (~30-60s).",
    }))
    .into_response()
}
