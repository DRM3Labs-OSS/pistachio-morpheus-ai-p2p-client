use serde::{Deserialize, Serialize};

use super::store::{TelemetryEvent, TelemetryStore};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryQuery {
    pub events: Vec<TelemetryEvent>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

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
    pub async fn query(
        &self,
        event_filter: Option<&str>,
        model_filter: Option<&str>,
        provider_filter: Option<&str>,
        session_filter: Option<&str>,
        ok_only: Option<bool>,
        limit: i64,
        offset: i64,
    ) -> TelemetryQuery {
        let conn = self.conn.lock().await;

        let mut conditions = Vec::new();
        let mut param_strings: Vec<String> = Vec::new();

        if let Some(e) = event_filter {
            conditions.push(format!("event = ?{}", param_strings.len() + 1));
            param_strings.push(e.to_string());
        }
        if let Some(m) = model_filter {
            conditions.push(format!("model = ?{}", param_strings.len() + 1));
            param_strings.push(m.to_string());
        }
        if let Some(p) = provider_filter {
            conditions.push(format!("provider LIKE ?{}", param_strings.len() + 1));
            param_strings.push(format!("%{}%", p));
        }
        if let Some(s) = session_filter {
            conditions.push(format!("session_id LIKE ?{}", param_strings.len() + 1));
            param_strings.push(format!("%{}%", s));
        }
        if let Some(ok) = ok_only {
            conditions.push(format!("ok = ?{}", param_strings.len() + 1));
            param_strings.push((ok as i32).to_string());
        }

        let where_sql = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };

        let count_sql = format!("SELECT COUNT(*) FROM telemetry {}", where_sql);
        let total: i64 = (|| -> Result<i64, rusqlite::Error> {
            let mut stmt = conn.prepare(&count_sql)?;
            for (i, v) in param_strings.iter().enumerate() {
                stmt.raw_bind_parameter(i + 1, v.as_str())?;
            }
            let mut rows = stmt.raw_query();
            rows.next()?.unwrap().get(0)
        })()
        .unwrap_or(0);

        let limit_idx = param_strings.len() + 1;
        let offset_idx = param_strings.len() + 2;
        let select_sql = format!(
            "SELECT id, ts, event, model, session_id, provider, provider_endpoint, bid_id,
                    total_ms, provider_ms, connect_ms, write_ms, read_ms,
                    prompt_tokens, completion_tokens, finish_reason,
                    tx_hash, stake_mor, method, request_bytes, response_bytes, response_type,
                    ok, error, error_class, source, trace_id, attempt, version
             FROM telemetry {} ORDER BY ts DESC LIMIT ?{} OFFSET ?{}",
            where_sql, limit_idx, offset_idx
        );

        let mut events = Vec::new();
        let result = (|| -> Result<(), rusqlite::Error> {
            let mut stmt = conn.prepare(&select_sql)?;
            for (i, v) in param_strings.iter().enumerate() {
                stmt.raw_bind_parameter(i + 1, v.as_str())?;
            }
            stmt.raw_bind_parameter(limit_idx, limit)?;
            stmt.raw_bind_parameter(offset_idx, offset)?;

            let mut rows = stmt.raw_query();
            while let Some(row) = rows.next()? {
                events.push(TelemetryEvent {
                    id: row.get(0)?,
                    ts: row.get(1)?,
                    event: row.get(2)?,
                    model: row.get(3)?,
                    session_id: row.get(4)?,
                    provider: row.get(5)?,
                    provider_endpoint: row.get(6)?,
                    bid_id: row.get(7)?,
                    total_ms: row.get(8)?,
                    provider_ms: row.get(9)?,
                    connect_ms: row.get(10)?,
                    write_ms: row.get(11)?,
                    read_ms: row.get(12)?,
                    prompt_tokens: row.get(13)?,
                    completion_tokens: row.get(14)?,
                    finish_reason: row.get(15)?,
                    tx_hash: row.get(16)?,
                    stake_mor: row.get(17)?,
                    method: row.get(18)?,
                    request_bytes: row.get(19)?,
                    response_bytes: row.get(20)?,
                    response_type: row.get(21)?,
                    ok: row.get::<usize, i32>(22)? != 0,
                    error: row.get(23)?,
                    error_class: row.get(24)?,
                    source: row.get(25)?,
                    trace_id: row.get(26)?,
                    attempt: row.get(27)?,
                    version: row.get(28)?,
                });
            }
            Ok(())
        })();

        if let Err(e) = result {
            tracing::warn!("telemetry query failed: {}", e);
        }

        TelemetryQuery {
            events,
            total,
            page: offset / limit.max(1),
            page_size: limit,
        }
    }

}
