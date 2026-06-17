//! Read-side queries and idle/expiry pruning for `ClaimStore`. Split out of
//! `claims.rs` to keep the write path separate from lookups.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};

use super::claims::{row_to_claim, Claim, ClaimStore};

impl ClaimStore {
    pub async fn get_by_claim_id(&self, claim_id: &str) -> Result<Option<Claim>> {
        let db = self.db().lock().await;
        Self::load_one(&db, "claim_id = ?1", claim_id)
    }

    pub async fn get_by_session_id(&self, session_id: &str) -> Result<Option<Claim>> {
        let db = self.db().lock().await;
        Self::load_one(&db, "session_id = ?1", session_id)
    }

    pub async fn get_by_key_and_model(
        &self,
        api_key_id: &str,
        model_id: &str,
    ) -> Result<Option<Claim>> {
        let db = self.db().lock().await;
        Self::load_one_two(
            &db,
            "api_key_id = ?1 AND model_id = ?2",
            api_key_id,
            model_id,
        )
    }

    pub async fn list_by_key(&self, api_key_id: &str) -> Result<Vec<Claim>> {
        let db = self.db().lock().await;
        Self::load_many(&db, "api_key_id = ?1", api_key_id)
    }

    pub async fn list_all(&self) -> Result<Vec<Claim>> {
        let db = self.db().lock().await;
        let mut stmt = db
            .prepare("SELECT claim_id, session_id, model_id, api_key_id, claimed_at, last_used_at, expires_at, idle_timeout_secs, requests_count, errors_count FROM session_claims ORDER BY claimed_at DESC")
            .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?;

        let claims = stmt
            .query_map([], |row| Ok(row_to_claim(row)))
            .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(claims)
    }

    pub async fn release_idle(&self) -> Result<usize> {
        let db = self.db().lock().await;
        let now = super::claims::now_secs();

        let mut idle: Vec<(String, String, String)> = Vec::new();
        {
            let mut stmt = db
                .prepare("SELECT claim_id, session_id, api_key_id FROM session_claims WHERE (last_used_at + idle_timeout_secs) < ?1")
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?;
            let mut rows = stmt
                .query([now])
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?;
            while let Some(row) = rows
                .next()
                .map_err(|e| Error::sdk("claim_store", format!("Row read failed: {}", e)))?
            {
                if let (Ok(a), Ok(b), Ok(c)) = (
                    row.get::<_, String>(0),
                    row.get::<_, String>(1),
                    row.get::<_, String>(2),
                ) {
                    idle.push((a, b, c));
                }
            }
        }

        for (cid, sid, kid) in &idle {
            super::claims::log_event(&db, cid, sid, kid, "idle_released", None);
        }

        let rows = db
            .execute(
                "DELETE FROM session_claims WHERE (last_used_at + idle_timeout_secs) < ?1",
                [now],
            )
            .map_err(|e| Error::sdk("claim_store", format!("Idle release failed: {}", e)))?;

        if rows > 0 {
            tracing::info!("Auto-released {} idle claims", rows);
        }

        Ok(rows)
    }

    pub async fn release_expired_sessions(&self, valid_session_ids: &[String]) -> Result<usize> {
        let db = self.db().lock().await;
        let all_claims: Vec<String> = {
            let mut stmt = db
                .prepare("SELECT session_id FROM session_claims")
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?;
            let results = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?
                .filter_map(|r| r.ok())
                .collect();
            results
        };

        let mut released = 0;
        for sid in &all_claims {
            if !valid_session_ids.contains(sid) {
                db.execute(
                    "DELETE FROM session_claims WHERE session_id = ?1",
                    [sid.as_str()],
                )
                .ok();
                released += 1;
            }
        }

        if released > 0 {
            tracing::info!("Released {} claims pointing to dead sessions", released);
        }

        Ok(released)
    }

    fn load_one(
        db: &rusqlite::Connection,
        where_clause: &str,
        param: &str,
    ) -> Result<Option<Claim>> {
        let sql = format!(
            "SELECT claim_id, session_id, model_id, api_key_id, claimed_at, last_used_at, expires_at, idle_timeout_secs, requests_count, errors_count FROM session_claims WHERE {}",
            where_clause
        );
        db.query_row(&sql, [param], |row| Ok(row_to_claim(row)))
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                _ => Err(Error::sdk("claim_store", format!("Query failed: {}", e))),
            })
    }

    fn load_one_two(
        db: &rusqlite::Connection,
        where_clause: &str,
        p1: &str,
        p2: &str,
    ) -> Result<Option<Claim>> {
        let sql = format!(
            "SELECT claim_id, session_id, model_id, api_key_id, claimed_at, last_used_at, expires_at, idle_timeout_secs, requests_count, errors_count FROM session_claims WHERE {}",
            where_clause
        );
        db.query_row(&sql, [p1, p2], |row| Ok(row_to_claim(row)))
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                _ => Err(Error::sdk("claim_store", format!("Query failed: {}", e))),
            })
    }

    fn load_many(
        db: &rusqlite::Connection,
        where_clause: &str,
        param: &str,
    ) -> Result<Vec<Claim>> {
        let sql = format!(
            "SELECT claim_id, session_id, model_id, api_key_id, claimed_at, last_used_at, expires_at, idle_timeout_secs, requests_count, errors_count FROM session_claims WHERE {} ORDER BY claimed_at DESC",
            where_clause
        );
        let mut stmt = db
            .prepare(&sql)
            .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?;

        let claims = stmt
            .query_map([param], |row| Ok(row_to_claim(row)))
            .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(claims)
    }

    pub async fn events(&self, limit: usize, claim_id: Option<&str>) -> Result<Vec<ClaimEvent>> {
        let db = self.db().lock().await;

        let row_to_event = |row: &rusqlite::Row| -> rusqlite::Result<ClaimEvent> {
            Ok(ClaimEvent {
                id: row.get(0)?,
                ts: row.get(1)?,
                claim_id: row.get(2)?,
                session_id: row.get(3)?,
                api_key_id: row.get(4)?,
                event: row.get(5)?,
                detail: row.get(6)?,
            })
        };

        let events: Vec<ClaimEvent> = if let Some(cid) = claim_id {
            let sql = format!(
                "SELECT id, ts, claim_id, session_id, api_key_id, event, detail FROM claim_events WHERE claim_id = ?1 ORDER BY id DESC LIMIT {}",
                limit
            );
            let mut stmt = db
                .prepare(&sql)
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?;
            let results = stmt
                .query_map([cid], row_to_event)
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?
                .filter_map(|r| r.ok())
                .collect();
            results
        } else {
            let sql = format!(
                "SELECT id, ts, claim_id, session_id, api_key_id, event, detail FROM claim_events ORDER BY id DESC LIMIT {}",
                limit
            );
            let mut stmt = db
                .prepare(&sql)
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?;
            let results = stmt
                .query_map([], row_to_event)
                .map_err(|e| Error::sdk("claim_store", format!("Query failed: {}", e)))?
                .filter_map(|r| r.ok())
                .collect();
            results
        };

        Ok(events)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimEvent {
    pub id: i64,
    pub ts: u64,
    pub claim_id: String,
    pub session_id: String,
    pub api_key_id: String,
    pub event: String,
    pub detail: Option<String>,
}
