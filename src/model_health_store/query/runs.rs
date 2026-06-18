//! Run-level reads: canary runs, run detail, per-model history, run delete.

use rusqlite::params;

use crate::model_health_store::schema::{CanaryRunSummary, ModelHealthRecord, ModelHealthStore};

impl ModelHealthStore {
    pub fn canary_runs(&self, limit: usize) -> Result<Vec<CanaryRunSummary>, String> {
        self.runs_by_source("canary", limit)
    }

    pub fn runs_by_source(
        &self,
        source: &str,
        limit: usize,
    ) -> Result<Vec<CanaryRunSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT run_id, MIN(created_at), COUNT(*),
                        SUM(CASE WHEN status = 'alive' THEN 1 ELSE 0 END),
                        SUM(CASE WHEN status != 'alive' THEN 1 ELSE 0 END)
                 FROM model_health
                 WHERE run_id IS NOT NULL AND source = ?1
                 GROUP BY run_id
                 ORDER BY MIN(created_at) DESC
                 LIMIT ?2",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map(params![source, limit as i64], |row| {
                Ok(CanaryRunSummary {
                    run_id: row.get(0)?,
                    started_at: row.get(1)?,
                    total: row.get(2)?,
                    alive: row.get(3)?,
                    failed: row.get(4)?,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Row error: {e}"))
    }

    pub fn delete_run(&self, run_id: &str) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let deleted = conn
            .execute(
                "DELETE FROM model_health WHERE run_id = ?1",
                params![run_id],
            )
            .map_err(|e| format!("Delete error: {e}"))?;
        Ok(deleted)
    }

    pub fn canary_run_detail(&self, run_id: &str) -> Result<Vec<ModelHealthRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, provider, model, status, latency_ms, prompt_tokens, completion_tokens,
                        response, error, attempts, source, run_id, created_at,
                        session_id, endpoint, stake_ms, cooldown_ms
                 FROM model_health WHERE run_id = ?1 ORDER BY created_at ASC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map(params![run_id], |row| {
                Ok(ModelHealthRecord {
                    id: row.get(0)?,
                    provider: row.get(1)?,
                    model: row.get(2)?,
                    status: row.get(3)?,
                    latency_ms: row.get(4)?,
                    prompt_tokens: row.get(5)?,
                    completion_tokens: row.get(6)?,
                    response: row.get(7)?,
                    error: row.get(8)?,
                    attempts: row.get(9)?,
                    source: row.get::<_, String>(10).unwrap_or_else(|_| "canary".into()),
                    run_id: row.get(11)?,
                    created_at: row.get(12)?,
                    session_id: row.get(13)?,
                    endpoint: row.get(14)?,
                    stake_ms: row.get(15)?,
                    cooldown_ms: row.get(16)?,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Row error: {e}"))
    }

    pub fn history(&self, model: &str, limit: usize) -> Result<Vec<ModelHealthRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, provider, model, status, latency_ms, prompt_tokens, completion_tokens,
                        response, error, attempts, source, run_id, created_at,
                        session_id, endpoint, stake_ms, cooldown_ms
                 FROM model_health WHERE model = ?1 ORDER BY created_at DESC LIMIT ?2",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map(params![model, limit as i64], |row| {
                Ok(ModelHealthRecord {
                    id: row.get(0)?,
                    provider: row.get(1)?,
                    model: row.get(2)?,
                    status: row.get(3)?,
                    latency_ms: row.get(4)?,
                    prompt_tokens: row.get(5)?,
                    completion_tokens: row.get(6)?,
                    response: row.get(7)?,
                    error: row.get(8)?,
                    attempts: row.get(9)?,
                    source: row.get::<_, String>(10).unwrap_or_else(|_| "canary".into()),
                    run_id: row.get(11)?,
                    created_at: row.get(12)?,
                    session_id: row.get(13)?,
                    endpoint: row.get(14)?,
                    stake_ms: row.get(15)?,
                    cooldown_ms: row.get(16)?,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Row error: {e}"))
    }
}
