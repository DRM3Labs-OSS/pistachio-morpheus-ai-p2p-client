use super::claims::{log_event, ClaimStore};
use crate::error::{Error, Result};
use rusqlite::OptionalExtension;

impl ClaimStore {
    async fn free_session(&self, id: &str) {
        if let Some(manager) = &self.sessions {
            manager.pool_mut().await.release(id);
        }
    }

    pub async fn release(&self, claim_id: &str, api_key_id: &str) -> Result<bool> {
        self.remove_claim(claim_id, Some(api_key_id)).await
    }

    pub async fn force_release(&self, claim_id: &str) -> Result<bool> {
        self.remove_claim(claim_id, None).await
    }

    async fn remove_claim(&self, id: &str, owner: Option<&str>) -> Result<bool> {
        let db = self.db().lock().await;
        let deleted:Option<(String,String)>=db.query_row(
            "DELETE FROM session_claims WHERE claim_id=?1 AND (?2 IS NULL OR api_key_id=?2) RETURNING session_id,api_key_id",
            rusqlite::params![id,owner],|row|Ok((row.get(0)?,row.get(1)?))
        ).optional().map_err(|e|Error::sdk("claim_store",e.to_string()))?;
        let Some((session, key)) = deleted else {
            return Ok(false);
        };
        log_event(
            &db,
            id,
            &session,
            &key,
            if owner.is_some() {
                "released"
            } else {
                "force_released"
            },
            None,
        );
        drop(db);
        self.free_session(&session).await;
        Ok(true)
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

        drop(db);
        for (_, sid, _) in idle {
            self.free_session(&sid).await;
        }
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

        let mut removed = Vec::new();
        for sid in &all_claims {
            if !valid_session_ids.contains(sid) {
                if db
                    .execute(
                        "DELETE FROM session_claims WHERE session_id = ?1",
                        [sid.as_str()],
                    )
                    .map_err(|e| Error::sdk("claim_store", e.to_string()))?
                    > 0
                {
                    removed.push(sid);
                }
            }
        }

        drop(db);
        let released = removed.len();
        for sid in removed {
            self.free_session(sid).await;
        }
        if released > 0 {
            tracing::info!("Released {} claims pointing to dead sessions", released);
        }

        Ok(released)
    }
}
