//! Aggregate reads: per-model summaries, histogram, and timeseries.

use rusqlite::params;

use crate::model_health_store::schema::{
    HistogramRow, ModelHealthStore, ModelHealthSummary, TimeseriesRow,
};

impl ModelHealthStore {
    pub fn summary(&self) -> Result<Vec<ModelHealthSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT provider, model,
                        COUNT(*) as total,
                        SUM(CASE WHEN status = 'alive' THEN 1 ELSE 0 END) as alive,
                        SUM(CASE WHEN status != 'alive' THEN 1 ELSE 0 END) as failed,
                        AVG(CASE WHEN status = 'alive' THEN latency_ms END) as avg_lat,
                        (SELECT status FROM model_health m2 WHERE m2.provider = model_health.provider AND m2.model = model_health.model ORDER BY created_at DESC LIMIT 1) as last_status,
                        MAX(created_at) as last_tested
                 FROM model_health
                 GROUP BY provider, model
                 ORDER BY MAX(created_at) DESC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map([], |row| {
                let total: i64 = row.get(2)?;
                let alive: i64 = row.get(3)?;
                let rate = if total > 0 {
                    alive as f64 / total as f64
                } else {
                    0.0
                };
                let confidence = if total < 2 {
                    "untested".to_string()
                } else if rate >= 0.8 {
                    "high".to_string()
                } else if rate >= 0.4 {
                    "medium".to_string()
                } else {
                    "low".to_string()
                };
                Ok(ModelHealthSummary {
                    provider: row.get(0)?,
                    model: row.get(1)?,
                    total_tests: total,
                    alive_count: alive,
                    fail_count: row.get(4)?,
                    success_rate: rate,
                    avg_latency_ms: row.get(5)?,
                    last_status: row.get(6)?,
                    last_tested_at: row.get(7)?,
                    confidence,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Row error: {e}"))
    }

    pub fn summary_by_source(&self, source: &str) -> Result<Vec<ModelHealthSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT provider, model,
                        COUNT(*) as total,
                        SUM(CASE WHEN status = 'alive' THEN 1 ELSE 0 END) as alive,
                        SUM(CASE WHEN status != 'alive' THEN 1 ELSE 0 END) as failed,
                        AVG(CASE WHEN status = 'alive' THEN latency_ms END) as avg_lat,
                        (SELECT status FROM model_health m2 WHERE m2.provider = model_health.provider AND m2.model = model_health.model AND m2.source = ?1 ORDER BY created_at DESC LIMIT 1) as last_status,
                        MAX(created_at) as last_tested
                 FROM model_health
                 WHERE source = ?1
                 GROUP BY provider, model
                 ORDER BY MAX(created_at) DESC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map(rusqlite::params![source], |row| {
                let total: i64 = row.get(2)?;
                let alive: i64 = row.get(3)?;
                let rate = if total > 0 {
                    alive as f64 / total as f64
                } else {
                    0.0
                };
                let confidence = if total < 2 {
                    "untested".to_string()
                } else if rate >= 0.8 {
                    "high".to_string()
                } else if rate >= 0.4 {
                    "medium".to_string()
                } else {
                    "low".to_string()
                };
                Ok(ModelHealthSummary {
                    provider: row.get(0)?,
                    model: row.get(1)?,
                    total_tests: total,
                    alive_count: alive,
                    fail_count: row.get(4)?,
                    success_rate: rate,
                    avg_latency_ms: row.get(5)?,
                    last_status: row.get(6)?,
                    last_tested_at: row.get(7)?,
                    confidence,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Row error: {e}"))
    }

    pub fn histogram(&self) -> Result<Vec<HistogramRow>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT provider, model, total_tests, total_alive, total_failed,
                        avg_latency_ms, total_prompt_tokens, total_completion_tokens,
                        first_tested_at, last_tested_at
                 FROM model_health_histogram ORDER BY last_tested_at DESC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map([], |row| {
                let total: i64 = row.get(2)?;
                let alive: i64 = row.get(3)?;
                Ok(HistogramRow {
                    provider: row.get(0)?,
                    model: row.get(1)?,
                    total_tests: total,
                    total_alive: alive,
                    total_failed: row.get(4)?,
                    success_rate: if total > 0 {
                        alive as f64 / total as f64
                    } else {
                        0.0
                    },
                    avg_latency_ms: row.get(5)?,
                    total_prompt_tokens: row.get(6)?,
                    total_completion_tokens: row.get(7)?,
                    first_tested_at: row.get(8)?,
                    last_tested_at: row.get(9)?,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Row error: {e}"))
    }

    pub fn timeseries(&self, model: &str, hours: u64) -> Result<Vec<TimeseriesRow>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT provider, model, source, bucket, success_count, fail_count,
                        avg_latency_ms, p95_latency_ms, total_prompt_tokens, total_completion_tokens
                 FROM model_health_timeseries
                 WHERE model = ?1 AND bucket >= strftime('%Y-%m-%dT%H', datetime('now', ?2))
                 ORDER BY bucket ASC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let offset = format!("-{} hours", hours);
        let rows = stmt
            .query_map(params![model, offset], |row| {
                Ok(TimeseriesRow {
                    provider: row.get(0)?,
                    model: row.get(1)?,
                    source: row.get(2)?,
                    bucket: row.get(3)?,
                    success_count: row.get(4)?,
                    fail_count: row.get(5)?,
                    avg_latency_ms: row.get(6)?,
                    p95_latency_ms: row.get(7)?,
                    total_prompt_tokens: row.get(8)?,
                    total_completion_tokens: row.get(9)?,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Row error: {e}"))
    }
}
