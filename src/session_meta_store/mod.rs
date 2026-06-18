//! Persistent session metadata cache.
//!
//! Maps chain session IDs to model names, bid IDs, providers, stakes, and
//! timestamps. Populated when sessions are first discovered (chain
//! enumeration, local open, marketplace cross-ref) so the metadata survives
//! restarts and deleted bids.
//!
//! Shares `~/.pistachio/pistachio.db` with ReceiptStore and TemplateStore.

use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::store_base;

#[derive(Debug, Clone)]
pub struct SessionMeta {
    pub session_id: String,
    pub model_name: String,
    pub model_id: String,
    pub bid_id: String,
    pub provider: String,
    pub provider_endpoint: String,
    pub stake_mor: String,
    pub ends_at: u64,
}

pub struct SessionMetaStore {
    conn: Mutex<Connection>,
}

impl SessionMetaStore {
    pub fn open() -> Result<Self, String> {
        let (conn, _path) = store_base::open("pistachio.db")?;
        let c = conn.lock().unwrap();
        Self::init(&c)?;
        drop(c);
        Ok(Self { conn })
    }

    pub fn open_at(path: PathBuf) -> Result<Self, String> {
        let c = Connection::open(&path).map_err(|e| format!("open: {e}"))?;
        Self::init(&c)?;
        Ok(Self {
            conn: Mutex::new(c),
        })
    }

    const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS session_meta (
            session_id TEXT PRIMARY KEY,
            model_name TEXT NOT NULL DEFAULT '',
            model_id TEXT NOT NULL DEFAULT '',
            bid_id TEXT NOT NULL DEFAULT '',
            provider TEXT NOT NULL DEFAULT '',
            provider_endpoint TEXT NOT NULL DEFAULT '',
            stake_mor TEXT NOT NULL DEFAULT '0',
            ends_at INTEGER NOT NULL DEFAULT 0,
            seen_at INTEGER NOT NULL DEFAULT 0
        )";

    fn init(conn: &Connection) -> Result<(), String> {
        store_base::apply_pragmas(conn, &["journal_mode=WAL"]);
        store_base::init_schema(conn, Self::SCHEMA)?;
        store_base::ensure_column(
            conn,
            "session_meta",
            "provider_endpoint",
            "TEXT NOT NULL DEFAULT ''",
        );
        Ok(())
    }

    pub fn upsert(&self, meta: &SessionMeta) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0) as i64;
        conn.execute(
            "INSERT INTO session_meta
             (session_id, model_name, model_id, bid_id, provider, provider_endpoint, stake_mor, ends_at, seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(session_id) DO UPDATE SET
                model_name = CASE WHEN excluded.model_name != '' THEN excluded.model_name
                                  ELSE session_meta.model_name END,
                model_id = CASE WHEN excluded.model_id != '' THEN excluded.model_id
                                ELSE session_meta.model_id END,
                bid_id = CASE WHEN excluded.bid_id != '' THEN excluded.bid_id
                              ELSE session_meta.bid_id END,
                provider = CASE WHEN excluded.provider != '' THEN excluded.provider
                                ELSE session_meta.provider END,
                provider_endpoint = CASE WHEN excluded.provider_endpoint != '' THEN excluded.provider_endpoint
                                         ELSE session_meta.provider_endpoint END,
                stake_mor = CASE WHEN excluded.stake_mor != '0' THEN excluded.stake_mor
                                 ELSE session_meta.stake_mor END,
                ends_at = CASE WHEN excluded.ends_at != 0 THEN excluded.ends_at
                               ELSE session_meta.ends_at END,
                seen_at = excluded.seen_at",
            params![
                meta.session_id.to_lowercase(),
                meta.model_name,
                meta.model_id.to_lowercase(),
                meta.bid_id.to_lowercase(),
                meta.provider.to_lowercase(),
                meta.provider_endpoint,
                meta.stake_mor,
                meta.ends_at as i64,
                now,
            ],
        )
        .map_err(|e| format!("upsert: {e}"))?;
        Ok(())
    }

    pub fn upsert_batch(&self, metas: &[SessionMeta]) -> Result<usize, String> {
        let conn = self.conn.lock().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0) as i64;
        let mut stmt = conn
            .prepare(
                "INSERT INTO session_meta
                 (session_id, model_name, model_id, bid_id, provider, provider_endpoint, stake_mor, ends_at, seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(session_id) DO UPDATE SET
                    model_name = CASE WHEN excluded.model_name != '' THEN excluded.model_name
                                      ELSE session_meta.model_name END,
                    model_id = CASE WHEN excluded.model_id != '' THEN excluded.model_id
                                    ELSE session_meta.model_id END,
                    bid_id = CASE WHEN excluded.bid_id != '' THEN excluded.bid_id
                                  ELSE session_meta.bid_id END,
                    provider = CASE WHEN excluded.provider != '' THEN excluded.provider
                                    ELSE session_meta.provider END,
                    provider_endpoint = CASE WHEN excluded.provider_endpoint != '' THEN excluded.provider_endpoint
                                             ELSE session_meta.provider_endpoint END,
                    stake_mor = CASE WHEN excluded.stake_mor != '0' THEN excluded.stake_mor
                                     ELSE session_meta.stake_mor END,
                    ends_at = CASE WHEN excluded.ends_at != 0 THEN excluded.ends_at
                                   ELSE session_meta.ends_at END,
                    seen_at = excluded.seen_at",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let mut count = 0;
        for m in metas {
            stmt.execute(params![
                m.session_id.to_lowercase(),
                m.model_name,
                m.model_id.to_lowercase(),
                m.bid_id.to_lowercase(),
                m.provider.to_lowercase(),
                m.provider_endpoint,
                m.stake_mor,
                m.ends_at as i64,
                now,
            ])
            .map_err(|e| format!("batch insert: {e}"))?;
            count += 1;
        }
        Ok(count)
    }

    pub fn get_model_name(&self, session_id: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT model_name FROM session_meta WHERE session_id = ?1 AND model_name != ''",
            params![session_id.to_lowercase()],
            |row| row.get::<_, String>(0),
        )
        .ok()
    }

    pub fn get(&self, session_id: &str) -> Option<SessionMeta> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT session_id, model_name, model_id, bid_id, provider, provider_endpoint, stake_mor, ends_at
             FROM session_meta WHERE session_id = ?1",
            params![session_id.to_lowercase()],
            |row| {
                Ok(SessionMeta {
                    session_id: row.get(0)?,
                    model_name: row.get(1)?,
                    model_id: row.get(2)?,
                    bid_id: row.get(3)?,
                    provider: row.get(4)?,
                    provider_endpoint: row.get(5)?,
                    stake_mor: row.get(6)?,
                    ends_at: row.get::<_, i64>(7)? as u64,
                })
            },
        )
        .ok()
    }

    pub fn get_provider_endpoint(&self, session_id: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT provider_endpoint FROM session_meta WHERE session_id = ?1 AND provider_endpoint != ''",
            params![session_id.to_lowercase()],
            |row| row.get::<_, String>(0),
        )
        .ok()
    }
}

#[cfg(test)]
mod tests;
