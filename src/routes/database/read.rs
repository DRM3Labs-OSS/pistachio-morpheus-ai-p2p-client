//! Read-only database endpoints: stats and export.

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;

use super::db_path;

/// GET /admin/api/database/stats
///
/// Returns table names, row counts, and file size.
pub async fn stats() -> impl IntoResponse {
    let path = db_path();
    if !path.exists() {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "pistachio.db not found" })),
        )
            .into_response();
    }

    let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let size_mb = format!("{:.1}", size_bytes as f64 / (1024.0 * 1024.0));

    let conn = match rusqlite::Connection::open_with_flags(
        &path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("open: {e}") })),
            )
                .into_response();
        }
    };

    // Discover tables from sqlite_master
    let mut tables = Vec::new();
    let mut stmt = match conn.prepare(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    ) {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("query: {e}") })),
            )
                .into_response();
        }
    };

    let table_names: Vec<String> = match stmt.query_map([], |row| row.get::<_, String>(0)) {
        Ok(rows) => rows.filter_map(|r| r.ok()).collect(),
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("list tables: {e}") })),
            )
                .into_response();
        }
    };

    for name in &table_names {
        // Safe: names come from sqlite_master, not user input.
        let count: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM [{}]", name), [], |row| {
                row.get(0)
            })
            .unwrap_or(0);
        tables.push(serde_json::json!({
            "name": name,
            "rows": count,
        }));
    }

    let display_path = path.to_string_lossy().replace(
        &dirs::home_dir()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        "~",
    );

    Json(serde_json::json!({
        "path": display_path,
        "sizeBytes": size_bytes,
        "sizeMb": size_mb,
        "tables": tables,
    }))
    .into_response()
}

/// GET /admin/api/database/export
///
/// Returns the raw SQLite file as an octet-stream download.
pub async fn export() -> impl IntoResponse {
    let path = db_path();
    if !path.exists() {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "pistachio.db not found" })),
        )
            .into_response();
    }

    match std::fs::read(&path) {
        Ok(data) => {
            let headers = [
                (
                    axum::http::header::CONTENT_TYPE,
                    "application/octet-stream".to_string(),
                ),
                (
                    axum::http::header::CONTENT_DISPOSITION,
                    "attachment; filename=\"pistachio.db\"".to_string(),
                ),
            ];
            (headers, data).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("read failed: {e}") })),
        )
            .into_response(),
    }
}
