use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::store_base;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelHealthRecord {
    pub id: Option<i64>,
    pub provider: String,
    pub model: String,
    pub status: String,
    pub latency_ms: Option<i64>,
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
    pub response: Option<String>,
    pub error: Option<String>,
    pub attempts: i32,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub run_id: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub stake_ms: Option<i64>,
    #[serde(default)]
    pub cooldown_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelHealthSummary {
    pub provider: String,
    pub model: String,
    pub total_tests: i64,
    pub alive_count: i64,
    pub fail_count: i64,
    pub success_rate: f64,
    pub avg_latency_ms: Option<f64>,
    pub last_status: String,
    pub last_tested_at: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeseriesRow {
    pub provider: String,
    pub model: String,
    pub source: String,
    pub bucket: String,
    pub success_count: i64,
    pub fail_count: i64,
    pub avg_latency_ms: Option<f64>,
    pub p95_latency_ms: Option<f64>,
    pub total_prompt_tokens: i64,
    pub total_completion_tokens: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistogramRow {
    pub provider: String,
    pub model: String,
    pub total_tests: i64,
    pub total_alive: i64,
    pub total_failed: i64,
    pub success_rate: f64,
    pub avg_latency_ms: Option<f64>,
    pub total_prompt_tokens: i64,
    pub total_completion_tokens: i64,
    pub first_tested_at: Option<String>,
    pub last_tested_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanaryRunSummary {
    pub run_id: String,
    pub started_at: String,
    pub total: i64,
    pub alive: i64,
    pub failed: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbStats {
    pub trace_count: i64,
    pub timeseries_count: i64,
    pub histogram_count: i64,
    pub db_size_bytes: i64,
}

pub struct ModelHealthStore {
    pub(crate) conn: Mutex<Connection>,
    #[allow(dead_code)]
    pub(crate) path: PathBuf,
}

impl ModelHealthStore {
    const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS model_health (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT NOT NULL,
            model TEXT NOT NULL,
            status TEXT NOT NULL,
            latency_ms INTEGER,
            prompt_tokens INTEGER,
            completion_tokens INTEGER,
            response TEXT,
            error TEXT,
            attempts INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_model_health_model ON model_health(model, created_at);
        CREATE INDEX IF NOT EXISTS idx_model_health_provider ON model_health(provider, model);";

    const SCHEMA_V2: &'static str =
        "CREATE INDEX IF NOT EXISTS idx_model_health_run ON model_health(run_id);
        CREATE INDEX IF NOT EXISTS idx_model_health_source ON model_health(source, created_at);

        CREATE TABLE IF NOT EXISTS model_health_timeseries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT NOT NULL,
            model TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT 'all',
            bucket TEXT NOT NULL,
            success_count INTEGER NOT NULL DEFAULT 0,
            fail_count INTEGER NOT NULL DEFAULT 0,
            avg_latency_ms REAL,
            p95_latency_ms REAL,
            total_prompt_tokens INTEGER NOT NULL DEFAULT 0,
            total_completion_tokens INTEGER NOT NULL DEFAULT 0,
            UNIQUE(provider, model, source, bucket)
        );

        CREATE TABLE IF NOT EXISTS model_health_histogram (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT NOT NULL,
            model TEXT NOT NULL,
            total_tests INTEGER NOT NULL DEFAULT 0,
            total_alive INTEGER NOT NULL DEFAULT 0,
            total_failed INTEGER NOT NULL DEFAULT 0,
            avg_latency_ms REAL,
            total_prompt_tokens INTEGER NOT NULL DEFAULT 0,
            total_completion_tokens INTEGER NOT NULL DEFAULT 0,
            first_tested_at TEXT,
            last_tested_at TEXT,
            UNIQUE(provider, model)
        );";

    pub fn open() -> Result<Self, String> {
        let (conn, path) = store_base::open("pistachio.db")?;
        let c = conn.lock().unwrap();
        store_base::init_schema(&c, Self::SCHEMA)?;

        store_base::ensure_column(
            &c,
            "model_health",
            "source",
            "TEXT NOT NULL DEFAULT 'canary'",
        );
        store_base::ensure_column(&c, "model_health", "run_id", "TEXT");
        store_base::ensure_column(&c, "model_health", "session_id", "TEXT");
        store_base::ensure_column(&c, "model_health", "endpoint", "TEXT");
        store_base::ensure_column(&c, "model_health", "stake_ms", "INTEGER");
        store_base::ensure_column(&c, "model_health", "cooldown_ms", "INTEGER");

        store_base::init_schema(&c, Self::SCHEMA_V2)?;

        drop(c);
        Ok(Self { conn, path })
    }

    pub fn record(&self, rec: &ModelHealthRecord) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let source = if rec.source.is_empty() {
            "canary"
        } else {
            &rec.source
        };
        conn.execute(
            "INSERT INTO model_health (provider, model, status, latency_ms, prompt_tokens, completion_tokens, response, error, attempts, source, run_id, session_id, endpoint, stake_ms, cooldown_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                rec.provider, rec.model, rec.status, rec.latency_ms,
                rec.prompt_tokens, rec.completion_tokens, rec.response,
                rec.error, rec.attempts, source, rec.run_id,
                rec.session_id, rec.endpoint, rec.stake_ms, rec.cooldown_ms,
            ],
        )
        .map_err(|e| format!("Insert failed: {e}"))?;

        let alive_inc: i64 = if rec.status == "alive" { 1 } else { 0 };
        let fail_inc: i64 = if rec.status != "alive" { 1 } else { 0 };
        conn.execute(
            "INSERT INTO model_health_histogram (provider, model, total_tests, total_alive, total_failed, avg_latency_ms, total_prompt_tokens, total_completion_tokens, first_tested_at, last_tested_at)
             VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, datetime('now'), datetime('now'))
             ON CONFLICT(provider, model) DO UPDATE SET
                total_tests = total_tests + 1,
                total_alive = total_alive + ?3,
                total_failed = total_failed + ?4,
                avg_latency_ms = CASE WHEN ?5 IS NOT NULL THEN
                    COALESCE((avg_latency_ms * (total_tests - 1) + ?5) / total_tests, ?5)
                    ELSE avg_latency_ms END,
                total_prompt_tokens = total_prompt_tokens + COALESCE(?6, 0),
                total_completion_tokens = total_completion_tokens + COALESCE(?7, 0),
                last_tested_at = datetime('now')",
            params![
                rec.provider, rec.model, alive_inc, fail_inc,
                rec.latency_ms, rec.prompt_tokens.unwrap_or(0), rec.completion_tokens.unwrap_or(0),
            ],
        )
        .map_err(|e| format!("Histogram upsert failed: {e}"))?;

        Ok(())
    }

    pub fn record_batch(&self, records: &[ModelHealthRecord]) -> Result<(), String> {
        for rec in records {
            self.record(rec)?;
        }
        Ok(())
    }
}
