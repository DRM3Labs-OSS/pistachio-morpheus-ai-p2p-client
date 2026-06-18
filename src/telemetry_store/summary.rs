use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::store::TelemetryStore;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySummary {
    pub total_events: i64,
    pub total_inferences: i64,
    pub total_opens: i64,
    pub total_closes: i64,
    pub success_rate: f64,
    pub avg_latency_ms: Option<f64>,
    pub total_prompt_tokens: i64,
    pub total_completion_tokens: i64,
    pub providers_seen: i64,
    pub models_seen: i64,
    pub oldest_event: Option<String>,
    pub newest_event: Option<String>,
    pub db_rows: i64,
}

impl TelemetryStore {
    pub async fn summary(&self) -> TelemetrySummary {
        let conn = self.conn.lock().await;
        let total_events: i64 = conn
            .query_row("SELECT COUNT(*) FROM telemetry", [], |r| r.get(0))
            .unwrap_or(0);
        let total_inferences: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM telemetry WHERE event = 'inference'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let total_opens: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM telemetry WHERE event = 'session.open'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let total_closes: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM telemetry WHERE event = 'session.close'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let ok_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM telemetry WHERE ok = 1", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        let avg_latency: Option<f64> = conn.query_row("SELECT AVG(total_ms) FROM telemetry WHERE event = 'inference' AND ok = 1 AND total_ms IS NOT NULL", [], |r| r.get(0)).unwrap_or(None);
        let total_pt: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(prompt_tokens), 0) FROM telemetry",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let total_ct: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(completion_tokens), 0) FROM telemetry",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let providers: i64 = conn
            .query_row(
                "SELECT COUNT(DISTINCT provider) FROM telemetry WHERE provider IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let models: i64 = conn
            .query_row(
                "SELECT COUNT(DISTINCT model) FROM telemetry WHERE model IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let oldest: Option<String> = conn
            .query_row(
                "SELECT datetime(ts/1000, 'unixepoch') FROM telemetry ORDER BY ts ASC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(None);
        let newest: Option<String> = conn
            .query_row(
                "SELECT datetime(ts/1000, 'unixepoch') FROM telemetry ORDER BY ts DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(None);

        TelemetrySummary {
            total_events,
            total_inferences,
            total_opens,
            total_closes,
            success_rate: if total_events > 0 {
                ok_count as f64 / total_events as f64
            } else {
                0.0
            },
            avg_latency_ms: avg_latency,
            total_prompt_tokens: total_pt,
            total_completion_tokens: total_ct,
            providers_seen: providers,
            models_seen: models,
            oldest_event: oldest,
            newest_event: newest,
            db_rows: total_events,
        }
    }

    pub async fn trim(&self, keep_rows: i64) -> i64 {
        let conn = self.conn.lock().await;
        let deleted: i64 = conn
            .execute(
                "DELETE FROM telemetry WHERE id NOT IN (SELECT id FROM telemetry ORDER BY ts DESC LIMIT ?1)",
                params![keep_rows],
            )
            .map(|n| n as i64)
            .unwrap_or(0);
        if deleted > 0 {
            tracing::info!(
                "Trimmed {} old telemetry rows (keeping {})",
                deleted,
                keep_rows
            );
        }
        deleted
    }
}
