use super::store::KeyStore;

impl KeyStore {
    pub fn get_aggregate_usage(&self) -> Result<serde_json::Value, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let today_requests: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM key_usage_log WHERE timestamp > datetime('now', '-1 day')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let today_tokens: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(tokens), 0) FROM key_usage_log WHERE timestamp > datetime('now', '-1 day')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let today_errors: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM key_usage_log WHERE timestamp > datetime('now', '-1 day') AND status != 200",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let total_requests: i64 = conn
            .query_row("SELECT COUNT(*) FROM key_usage_log", [], |r| r.get(0))
            .unwrap_or(0);

        let total_tokens: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(tokens), 0) FROM key_usage_log",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let mut by_key_stmt = conn
            .prepare(
                "SELECT l.key_id,
                        CASE WHEN l.key_id = '__local__' THEN 'Local (serve)' ELSE COALESCE(k.name, '') END,
                        COUNT(*) as requests, COALESCE(SUM(l.tokens), 0) as tokens,
                        COALESCE(AVG(l.latency_ms), 0) as avg_latency,
                        SUM(CASE WHEN l.status != 200 THEN 1 ELSE 0 END) as errors,
                        MAX(l.timestamp) as last_used
                 FROM key_usage_log l LEFT JOIN api_keys k ON l.key_id = k.id
                 GROUP BY l.key_id ORDER BY requests DESC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let by_key: Vec<serde_json::Value> = by_key_stmt
            .query_map([], |row| {
                Ok(serde_json::json!({
                    "key_id": row.get::<_, String>(0)?,
                    "name": row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    "requests": row.get::<_, i64>(2)?,
                    "tokens": row.get::<_, i64>(3)?,
                    "avg_latency_ms": row.get::<_, f64>(4)?,
                    "errors": row.get::<_, i64>(5)?,
                    "last_used": row.get::<_, Option<String>>(6)?,
                }))
            })
            .map_err(|e| format!("Query error: {e}"))?
            .filter_map(|r| r.ok())
            .collect();

        let mut by_source_stmt = conn
            .prepare(
                "SELECT COALESCE(source, 'unknown') as src, COUNT(*) as requests,
                        COALESCE(SUM(tokens), 0) as tokens,
                        COALESCE(AVG(latency_ms), 0) as avg_latency
                 FROM key_usage_log GROUP BY src ORDER BY requests DESC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let by_source: Vec<serde_json::Value> = by_source_stmt
            .query_map([], |row| {
                Ok(serde_json::json!({
                    "source": row.get::<_, String>(0)?,
                    "requests": row.get::<_, i64>(1)?,
                    "tokens": row.get::<_, i64>(2)?,
                    "avg_latency_ms": row.get::<_, f64>(3)?,
                }))
            })
            .map_err(|e| format!("Query error: {e}"))?
            .filter_map(|r| r.ok())
            .collect();

        let mut by_model_stmt = conn
            .prepare(
                "SELECT model, COUNT(*) as requests, COALESCE(SUM(tokens), 0) as tokens
                 FROM key_usage_log WHERE model IS NOT NULL
                 GROUP BY model ORDER BY requests DESC LIMIT 20",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let by_model: Vec<serde_json::Value> = by_model_stmt
            .query_map([], |row| {
                Ok(serde_json::json!({
                    "model": row.get::<_, String>(0)?,
                    "requests": row.get::<_, i64>(1)?,
                    "tokens": row.get::<_, i64>(2)?,
                }))
            })
            .map_err(|e| format!("Query error: {e}"))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(serde_json::json!({
            "today": {
                "requests": today_requests,
                "tokens": today_tokens,
                "errors": today_errors,
            },
            "all_time": {
                "requests": total_requests,
                "tokens": total_tokens,
            },
            "by_key": by_key,
            "by_model": by_model,
            "by_source": by_source,
        }))
    }
}
