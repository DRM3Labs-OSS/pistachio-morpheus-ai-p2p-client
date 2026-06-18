//! Read + maintenance queries for the model-health store.
//!
//! Aggregate reads live in `summaries`, run-level reads in `runs`; this file
//! keeps the retention/maintenance operations (compact, flush, clear, stats).

mod runs;
mod summaries;

use rusqlite::params;

use super::schema::{DbStats, ModelHealthStore};

impl ModelHealthStore {
    pub fn compact(&self, retain_days: u64) -> Result<(usize, usize), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let cutoff = format!("-{} days", retain_days);

        conn.execute(
            "INSERT OR REPLACE INTO model_health_timeseries
                (provider, model, source, bucket, success_count, fail_count,
                 avg_latency_ms, total_prompt_tokens, total_completion_tokens)
             SELECT provider, model, source,
                    strftime('%Y-%m-%dT%H', created_at) as bucket,
                    SUM(CASE WHEN status = 'alive' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN status != 'alive' THEN 1 ELSE 0 END),
                    AVG(CASE WHEN status = 'alive' THEN latency_ms END),
                    SUM(COALESCE(prompt_tokens, 0)),
                    SUM(COALESCE(completion_tokens, 0))
             FROM model_health
             WHERE created_at < datetime('now', ?1)
             GROUP BY provider, model, source, strftime('%Y-%m-%dT%H', created_at)",
            params![cutoff],
        )
        .map_err(|e| format!("Compact failed: {e}"))?;

        let ts_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM model_health_timeseries", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);

        let deleted = conn
            .execute(
                "DELETE FROM model_health WHERE created_at < datetime('now', ?1)",
                params![cutoff],
            )
            .map_err(|e| format!("Delete failed: {e}"))?;

        let _ = conn.execute("PRAGMA optimize", []);

        Ok((deleted, ts_count as usize))
    }

    pub fn flush_all_traces(&self) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT OR REPLACE INTO model_health_timeseries
                (provider, model, source, bucket, success_count, fail_count,
                 avg_latency_ms, total_prompt_tokens, total_completion_tokens)
             SELECT provider, model, source,
                    strftime('%Y-%m-%dT%H', created_at) as bucket,
                    SUM(CASE WHEN status = 'alive' THEN 1 ELSE 0 END),
                    SUM(CASE WHEN status != 'alive' THEN 1 ELSE 0 END),
                    AVG(CASE WHEN status = 'alive' THEN latency_ms END),
                    SUM(COALESCE(prompt_tokens, 0)),
                    SUM(COALESCE(completion_tokens, 0))
             FROM model_health
             GROUP BY provider, model, source, strftime('%Y-%m-%dT%H', created_at)",
            [],
        )
        .map_err(|e| format!("Compact failed: {e}"))?;

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM model_health", [], |r| r.get(0))
            .unwrap_or(0);
        conn.execute("DELETE FROM model_health", [])
            .map_err(|e| format!("Flush failed: {e}"))?;

        Ok(count as usize)
    }

    pub fn clear(&self) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM model_health", [], |r| r.get(0))
            .unwrap_or(0);
        conn.execute("DELETE FROM model_health", [])
            .map_err(|e| format!("Clear failed: {e}"))?;
        conn.execute("DELETE FROM model_health_timeseries", [])
            .map_err(|e| format!("Clear timeseries failed: {e}"))?;
        conn.execute("DELETE FROM model_health_histogram", [])
            .map_err(|e| format!("Clear histogram failed: {e}"))?;
        Ok(count as usize)
    }

    pub fn db_stats(&self) -> Result<DbStats, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let trace_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM model_health", [], |r| r.get(0))
            .unwrap_or(0);
        let timeseries_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM model_health_timeseries", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        let histogram_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM model_health_histogram", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        let db_size: i64 = conn
            .query_row(
                "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        Ok(DbStats {
            trace_count,
            timeseries_count,
            histogram_count,
            db_size_bytes: db_size,
        })
    }
}
