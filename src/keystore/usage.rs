use rusqlite::params;

use super::store::{KeyStore, KeyUsageStats, UsageEntry};

impl KeyStore {
    pub fn check_rate_limit(
        &self,
        key_id: &str,
        rpm: Option<i64>,
        rpd: Option<i64>,
    ) -> Result<bool, String> {
        if rpm.is_none() && rpd.is_none() {
            return Ok(true);
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        if let Some(limit) = rpm {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM key_usage_log WHERE key_id = ?1 AND timestamp > datetime('now', '-1 minute')",
                    [key_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Rate limit check error: {e}"))?;
            if count >= limit {
                return Ok(false);
            }
        }

        if let Some(limit) = rpd {
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM key_usage_log WHERE key_id = ?1 AND timestamp > datetime('now', '-1 day')",
                    [key_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Rate limit check error: {e}"))?;
            if count >= limit {
                return Ok(false);
            }
        }

        Ok(true)
    }

    pub fn log_usage(
        &self,
        key_id: &str,
        model: Option<&str>,
        tokens: Option<i64>,
        latency_ms: Option<i64>,
        status: i32,
        source: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO key_usage_log (key_id, model, tokens, latency_ms, status, source) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![key_id, model, tokens, latency_ms, status, source],
        )
        .map_err(|e| format!("Usage log error: {e}"))?;
        Ok(())
    }

    pub fn get_usage_stats(&self, key_id: &str) -> Result<KeyUsageStats, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let total_requests: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM key_usage_log WHERE key_id = ?1",
                [key_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let total_tokens: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(tokens), 0) FROM key_usage_log WHERE key_id = ?1",
                [key_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let requests_today: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM key_usage_log WHERE key_id = ?1 AND timestamp > datetime('now', '-1 day')",
                [key_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let tokens_today: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(tokens), 0) FROM key_usage_log WHERE key_id = ?1 AND timestamp > datetime('now', '-1 day')",
                [key_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let requests_this_minute: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM key_usage_log WHERE key_id = ?1 AND timestamp > datetime('now', '-1 minute')",
                [key_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        Ok(KeyUsageStats {
            total_requests,
            total_tokens,
            requests_today,
            tokens_today,
            requests_this_minute,
        })
    }

    pub fn get_usage_history(&self, key_id: &str, limit: usize) -> Result<Vec<UsageEntry>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, key_id, timestamp, model, tokens, latency_ms, status
                 FROM key_usage_log WHERE key_id = ?1 ORDER BY timestamp DESC LIMIT ?2",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map(params![key_id, limit as i64], |row| {
                Ok(UsageEntry {
                    id: row.get(0)?,
                    key_id: row.get(1)?,
                    timestamp: row.get(2)?,
                    model: row.get(3)?,
                    tokens: row.get(4)?,
                    latency_ms: row.get(5)?,
                    status: row.get(6)?,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?
            .collect::<Result<Vec<_>, _>>();

        rows.map_err(|e| format!("Row error: {e}"))
    }

}
