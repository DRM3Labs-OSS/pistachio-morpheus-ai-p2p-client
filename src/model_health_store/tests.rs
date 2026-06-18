use super::schema::*;
use rusqlite::Connection;
use std::sync::Mutex;

fn test_store() -> ModelHealthStore {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch(
        "CREATE TABLE model_health (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT NOT NULL, model TEXT NOT NULL, status TEXT NOT NULL,
            latency_ms INTEGER, prompt_tokens INTEGER, completion_tokens INTEGER,
            response TEXT, error TEXT, attempts INTEGER NOT NULL DEFAULT 1,
            source TEXT NOT NULL DEFAULT 'canary', run_id TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            session_id TEXT, endpoint TEXT, stake_ms INTEGER, cooldown_ms INTEGER
        );
        CREATE TABLE model_health_timeseries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT NOT NULL, model TEXT NOT NULL, source TEXT NOT NULL DEFAULT 'all',
            bucket TEXT NOT NULL, success_count INTEGER NOT NULL DEFAULT 0,
            fail_count INTEGER NOT NULL DEFAULT 0, avg_latency_ms REAL, p95_latency_ms REAL,
            total_prompt_tokens INTEGER NOT NULL DEFAULT 0,
            total_completion_tokens INTEGER NOT NULL DEFAULT 0,
            UNIQUE(provider, model, source, bucket)
        );
        CREATE TABLE model_health_histogram (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            provider TEXT NOT NULL, model TEXT NOT NULL,
            total_tests INTEGER NOT NULL DEFAULT 0, total_alive INTEGER NOT NULL DEFAULT 0,
            total_failed INTEGER NOT NULL DEFAULT 0, avg_latency_ms REAL,
            total_prompt_tokens INTEGER NOT NULL DEFAULT 0,
            total_completion_tokens INTEGER NOT NULL DEFAULT 0,
            first_tested_at TEXT, last_tested_at TEXT,
            UNIQUE(provider, model)
        );",
    )
    .unwrap();
    std::mem::forget(dir);
    ModelHealthStore {
        conn: Mutex::new(conn),
        path,
    }
}

#[test]
fn record_updates_histogram() {
    let store = test_store();
    store
        .record(&ModelHealthRecord {
            id: None,
            provider: "0xabc".into(),
            model: "glm-4.7".into(),
            status: "alive".into(),
            latency_ms: Some(3400),
            prompt_tokens: Some(16),
            completion_tokens: Some(95),
            response: Some("42".into()),
            error: None,
            attempts: 1,
            source: "canary".into(),
            run_id: Some("run1".into()),
            created_at: String::new(),
            session_id: None,
            endpoint: None,
            stake_ms: None,
            cooldown_ms: None,
        })
        .unwrap();

    store
        .record(&ModelHealthRecord {
            id: None,
            provider: "0xabc".into(),
            model: "glm-4.7".into(),
            status: "failed".into(),
            latency_ms: Some(17000),
            prompt_tokens: None,
            completion_tokens: None,
            response: None,
            error: Some("provider sync".into()),
            attempts: 3,
            source: "chat".into(),
            run_id: None,
            created_at: String::new(),
            session_id: None,
            endpoint: None,
            stake_ms: None,
            cooldown_ms: None,
        })
        .unwrap();

    let hist = store.histogram().unwrap();
    assert_eq!(hist.len(), 1);
    assert_eq!(hist[0].total_tests, 2);
    assert_eq!(hist[0].total_alive, 1);
    assert_eq!(hist[0].total_failed, 1);

    let summaries = store.summary().unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].total_tests, 2);

    let runs = store.canary_runs(10).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].run_id, "run1");
    assert_eq!(runs[0].total, 1);
}

#[test]
fn db_stats_works() {
    let store = test_store();
    let stats = store.db_stats().unwrap();
    assert_eq!(stats.trace_count, 0);
    assert_eq!(stats.histogram_count, 0);
}
