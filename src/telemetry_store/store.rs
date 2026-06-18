use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, Mutex};

use crate::store_base;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryEvent {
    pub id: Option<i64>,
    pub ts: i64,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bid_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connect_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub write_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stake_mor: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_bytes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_bytes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_type: Option<String>,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl TelemetryEvent {
    pub fn inference(model: &str, session_id: &str, provider: &str) -> Self {
        Self {
            event: "inference".into(),
            model: Some(model.into()),
            session_id: Some(session_id.into()),
            provider: Some(provider.into()),
            ..Self::empty()
        }
    }

    pub fn session_open(model: &str) -> Self {
        Self {
            event: "session.open".into(),
            model: Some(model.into()),
            ..Self::empty()
        }
    }

    pub fn session_close(session_id: &str) -> Self {
        Self {
            event: "session.close".into(),
            session_id: Some(session_id.into()),
            ..Self::empty()
        }
    }

    fn empty() -> Self {
        Self {
            id: None,
            ts: now_ms(),
            event: String::new(),
            model: None,
            session_id: None,
            provider: None,
            provider_endpoint: None,
            bid_id: None,
            total_ms: None,
            provider_ms: None,
            connect_ms: None,
            write_ms: None,
            read_ms: None,
            prompt_tokens: None,
            completion_tokens: None,
            finish_reason: None,
            tx_hash: None,
            stake_mor: None,
            method: None,
            request_bytes: None,
            response_bytes: None,
            response_type: None,
            ok: true,
            error: None,
            error_class: None,
            source: None,
            trace_id: None,
            attempt: None,
            version: Some(env!("CARGO_PKG_VERSION").to_string()),
        }
    }
}

pub struct TelemetryStore {
    pub(crate) conn: Mutex<Connection>,
    write_tx: mpsc::UnboundedSender<TelemetryEvent>,
}

impl TelemetryStore {
    const SCHEMA: &'static str =
        "CREATE TABLE IF NOT EXISTS telemetry (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ts INTEGER NOT NULL,
            event TEXT NOT NULL,
            model TEXT, session_id TEXT, provider TEXT, provider_endpoint TEXT, bid_id TEXT,
            total_ms INTEGER, provider_ms INTEGER, connect_ms INTEGER, write_ms INTEGER, read_ms INTEGER,
            prompt_tokens INTEGER, completion_tokens INTEGER, finish_reason TEXT,
            tx_hash TEXT, stake_mor REAL, method TEXT, request_bytes INTEGER, response_bytes INTEGER, response_type TEXT,
            ok INTEGER NOT NULL DEFAULT 1,
            error TEXT, error_class TEXT, source TEXT, trace_id TEXT, attempt INTEGER, version TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_telemetry_ts ON telemetry(ts);
        CREATE INDEX IF NOT EXISTS idx_telemetry_event ON telemetry(event, ts);
        CREATE INDEX IF NOT EXISTS idx_telemetry_model ON telemetry(model, ts);
        CREATE INDEX IF NOT EXISTS idx_telemetry_session ON telemetry(session_id, ts);
        CREATE INDEX IF NOT EXISTS idx_telemetry_provider ON telemetry(provider, ts);";

    pub fn open() -> Result<Self, String> {
        let (std_conn, path) = store_base::open("telemetry.db")?;
        let conn = std_conn.into_inner().unwrap();
        store_base::apply_pragmas(&conn, &["journal_mode=WAL", "synchronous=NORMAL"]);
        store_base::init_schema(&conn, Self::SCHEMA)?;

        let writer_path = path.clone();
        let (write_tx, mut write_rx) = mpsc::unbounded_channel::<TelemetryEvent>();

        std::thread::spawn(move || {
            let wc = match Connection::open(&writer_path) {
                Ok(c) => c,
                Err(e) => {
                    tracing::error!("telemetry writer open failed: {e}");
                    return;
                }
            };
            let _ = wc.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;");

            while let Some(event) = write_rx.blocking_recv() {
                if let Err(e) = wc.execute(
                    "INSERT INTO telemetry (
                        ts, event, model, session_id, provider, provider_endpoint, bid_id,
                        total_ms, provider_ms, connect_ms, write_ms, read_ms,
                        prompt_tokens, completion_tokens, finish_reason,
                        tx_hash, stake_mor, method, request_bytes, response_bytes, response_type,
                        ok, error, error_class, source, trace_id, attempt, version
                    ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28)",
                    params![
                        event.ts, event.event, event.model, event.session_id, event.provider,
                        event.provider_endpoint, event.bid_id, event.total_ms, event.provider_ms,
                        event.connect_ms, event.write_ms, event.read_ms, event.prompt_tokens,
                        event.completion_tokens, event.finish_reason, event.tx_hash, event.stake_mor,
                        event.method, event.request_bytes, event.response_bytes, event.response_type,
                        event.ok as i32, event.error, event.error_class, event.source, event.trace_id,
                        event.attempt, event.version,
                    ],
                ) {
                    tracing::warn!("telemetry write failed: {e}");
                }
            }
        });

        Ok(Self {
            conn: Mutex::new(conn),
            write_tx,
        })
    }

    pub fn record(&self, event: &TelemetryEvent) {
        let _ = self.write_tx.send(event.clone());
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
