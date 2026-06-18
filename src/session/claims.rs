//! Session claim store — mutex for consumer lane ownership. A client claims a
//! session via API key for exclusive lane access; claims persist in SQLite so
//! they survive restarts. Read-side queries live in `claims_query`.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;

pub use super::claims_query::ClaimEvent;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claim {
    pub claim_id: String,
    pub session_id: String,
    pub model_id: String,
    pub api_key_id: String,
    pub claimed_at: u64,
    pub last_used_at: u64,
    pub expires_at: u64,
    pub idle_timeout_secs: u64,
    pub requests_count: u64,
    pub errors_count: u64,
}

pub struct ClaimStore {
    db: Arc<tokio::sync::Mutex<rusqlite::Connection>>,
    lanes: Option<Arc<crate::lane::LaneManager>>,
}

impl ClaimStore {
    pub(super) fn db(&self) -> &Arc<tokio::sync::Mutex<rusqlite::Connection>> {
        &self.db
    }

    pub fn set_lane_manager(&mut self, lanes: Arc<crate::lane::LaneManager>) {
        self.lanes = Some(lanes);
    }

    pub fn open() -> Result<Self> {
        let dir = dirs::home_dir()
            .unwrap_or_else(|| Path::new(".").to_path_buf())
            .join(".pistachio");
        std::fs::create_dir_all(&dir)
            .map_err(|e| Error::sdk("claim_store", format!("Cannot create ~/.pistachio: {}", e)))?;
        let db_path = dir.join("claims.db");
        let conn = rusqlite::Connection::open(&db_path)
            .map_err(|e| Error::sdk("claim_store", format!("Failed to open claims DB: {}", e)))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS session_claims (
                claim_id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL UNIQUE,
                model_id TEXT NOT NULL,
                api_key_id TEXT NOT NULL,
                claimed_at INTEGER NOT NULL,
                last_used_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL,
                idle_timeout_secs INTEGER NOT NULL DEFAULT 300,
                requests_count INTEGER NOT NULL DEFAULT 0,
                errors_count INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS claim_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts INTEGER NOT NULL,
                claim_id TEXT NOT NULL,
                session_id TEXT NOT NULL,
                api_key_id TEXT NOT NULL,
                event TEXT NOT NULL,
                detail TEXT
            );",
        )
        .map_err(|e| Error::sdk("claim_store", format!("Schema init failed: {}", e)))?;

        let store = Self {
            db: Arc::new(tokio::sync::Mutex::new(conn)),
            lanes: None,
        };

        let pruned = store.prune_expired_sync("boot")?;
        if pruned > 0 {
            tracing::info!("Pruned {} expired claims on boot", pruned);
        }

        Ok(store)
    }

    pub async fn claim(
        &self,
        session_id: &str,
        model_id: &str,
        api_key_id: &str,
        expires_at: u64,
        idle_timeout_secs: u64,
    ) -> Result<Claim> {
        let db = self.db.lock().await;
        let now = now_secs();

        // Check if session is already claimed
        let existing: Option<String> = db
            .query_row(
                "SELECT claim_id FROM session_claims WHERE session_id = ?1",
                [session_id],
                |row| row.get(0),
            )
            .ok();

        if let Some(existing_id) = existing {
            return Err(Error::sdk(
                "already_claimed",
                format!(
                    "Session {} already claimed ({})",
                    &session_id[..12.min(session_id.len())],
                    existing_id
                ),
            ));
        }

        let claim_id = format!("clm_{}", &uuid::Uuid::new_v4().to_string()[..12]);

        db.execute(
            "INSERT INTO session_claims (claim_id, session_id, model_id, api_key_id, claimed_at, last_used_at, expires_at, idle_timeout_secs, requests_count, errors_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 0)",
            rusqlite::params![claim_id, session_id, model_id, api_key_id, now, now, expires_at, idle_timeout_secs],
        )
        .map_err(|e| Error::sdk("claim_store", format!("Insert failed: {}", e)))?;

        log_event(&db, &claim_id, session_id, api_key_id, "claimed", None);
        tracing::info!(
            "Claimed session {} as {} for key {}",
            &session_id[..12.min(session_id.len())],
            claim_id,
            &api_key_id[..8.min(api_key_id.len())]
        );

        Ok(Claim {
            claim_id,
            session_id: session_id.to_string(),
            model_id: model_id.to_string(),
            api_key_id: api_key_id.to_string(),
            claimed_at: now,
            last_used_at: now,
            expires_at,
            idle_timeout_secs,
            requests_count: 0,
            errors_count: 0,
        })
    }

    pub async fn release(&self, claim_id: &str, api_key_id: &str) -> Result<bool> {
        let db = self.db.lock().await;

        let session_id: Option<String> = db
            .query_row(
                "SELECT session_id FROM session_claims WHERE claim_id = ?1",
                [claim_id],
                |row| row.get(0),
            )
            .ok();

        let rows = db
            .execute(
                "DELETE FROM session_claims WHERE claim_id = ?1 AND api_key_id = ?2",
                [claim_id, api_key_id],
            )
            .map_err(|e| Error::sdk("claim_store", format!("Delete failed: {}", e)))?;

        if rows > 0 {
            log_event(
                &db,
                claim_id,
                session_id.as_deref().unwrap_or(""),
                api_key_id,
                "released",
                None,
            );
            tracing::info!("Released claim {}", claim_id);
        }

        Ok(rows > 0)
    }

    pub async fn force_release(&self, claim_id: &str) -> Result<bool> {
        let db = self.db.lock().await;
        let rows = db
            .execute("DELETE FROM session_claims WHERE claim_id = ?1", [claim_id])
            .map_err(|e| Error::sdk("claim_store", format!("Delete failed: {}", e)))?;
        Ok(rows > 0)
    }

    pub async fn touch(&self, claim_id: &str, is_error: bool) -> Result<()> {
        let db = self.db.lock().await;
        let now = now_secs();

        if is_error {
            db.execute(
                "UPDATE session_claims SET last_used_at = ?1, requests_count = requests_count + 1, errors_count = errors_count + 1 WHERE claim_id = ?2",
                rusqlite::params![now, claim_id],
            )
        } else {
            db.execute(
                "UPDATE session_claims SET last_used_at = ?1, requests_count = requests_count + 1 WHERE claim_id = ?2",
                rusqlite::params![now, claim_id],
            )
        }
        .map_err(|e| Error::sdk("claim_store", format!("Touch failed: {}", e)))?;

        Ok(())
    }

    fn prune_expired_sync(&self, _msg: &str) -> Result<usize> {
        // Boot pruning happens in release_expired_sessions after pool loads.
        Ok(0)
    }
}

pub(super) fn row_to_claim(row: &rusqlite::Row) -> Claim {
    Claim {
        claim_id: row.get(0).unwrap_or_default(),
        session_id: row.get(1).unwrap_or_default(),
        model_id: row.get(2).unwrap_or_default(),
        api_key_id: row.get(3).unwrap_or_default(),
        claimed_at: row.get(4).unwrap_or(0),
        last_used_at: row.get(5).unwrap_or(0),
        expires_at: row.get(6).unwrap_or(0),
        idle_timeout_secs: row.get(7).unwrap_or(300),
        requests_count: row.get(8).unwrap_or(0),
        errors_count: row.get(9).unwrap_or(0),
    }
}

pub(super) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
pub(super) fn log_event(
    db: &rusqlite::Connection,
    claim_id: &str,
    session_id: &str,
    api_key_id: &str,
    event: &str,
    detail: Option<&str>,
) {
    let _ = db.execute(
        "INSERT INTO claim_events (ts, claim_id, session_id, api_key_id, event, detail) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![now_secs(), claim_id, session_id, api_key_id, event, detail],
    );
}
