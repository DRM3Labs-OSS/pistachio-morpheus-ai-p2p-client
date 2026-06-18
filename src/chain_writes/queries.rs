//! Read paths over the chain-write ledger (lists, get, stuck count, decode).

use rusqlite::{params, OptionalExtension};

use super::{ChainWrite, ChainWriteStore};

impl ChainWriteStore {
    /// All writes for a wallet where chain has not yet reflected the state.
    pub fn list_unreflected(&self, wallet: &str) -> Result<Vec<ChainWrite>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, kind, wallet_address, session_id, tx_hash, operation_id,
                        payload, created_at, chain_confirmed_at,
                        chain_reflected_at, chain_last_checked_at
                 FROM chain_writes
                 WHERE wallet_address = ?1 AND chain_reflected_at IS NULL
                 ORDER BY created_at ASC",
            )
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows = stmt
            .query_map(params![wallet], Self::row_to_write)
            .map_err(|e| format!("Query failed: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Row decode: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_recent(&self, wallet: &str, limit: u32) -> Result<Vec<ChainWrite>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, kind, wallet_address, session_id, tx_hash, operation_id,
                        payload, created_at, chain_confirmed_at,
                        chain_reflected_at, chain_last_checked_at
                 FROM chain_writes
                 WHERE wallet_address = ?1
                 ORDER BY created_at DESC
                 LIMIT ?2",
            )
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows = stmt
            .query_map(params![wallet, limit as i64], Self::row_to_write)
            .map_err(|e| format!("Query failed: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Row decode: {e}"))?);
        }
        Ok(out)
    }

    pub fn get(&self, id: &str) -> Result<Option<ChainWrite>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, kind, wallet_address, session_id, tx_hash, operation_id,
                    payload, created_at, chain_confirmed_at,
                    chain_reflected_at, chain_last_checked_at
             FROM chain_writes WHERE id = ?1",
            params![id],
            Self::row_to_write,
        )
        .optional()
        .map_err(|e| format!("Query failed: {e}"))
    }

    /// Count of unreflected rows older than `older_than_secs`, across all wallets.
    /// Used for diagnostic summaries.
    pub fn count_stuck(&self, older_than_secs: i64) -> Result<u32, String> {
        let conn = self.conn.lock().unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM chain_writes
                 WHERE chain_reflected_at IS NULL
                   AND created_at <= datetime('now', ?1 || ' seconds')",
                params![format!("-{}", older_than_secs)],
                |row| row.get(0),
            )
            .map_err(|e| format!("Count failed: {e}"))?;
        Ok(n as u32)
    }

    pub(super) fn row_to_write(row: &rusqlite::Row) -> rusqlite::Result<ChainWrite> {
        let payload_str: Option<String> = row.get(6)?;
        let payload: Option<serde_json::Value> = payload_str
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok());
        Ok(ChainWrite {
            id: row.get(0)?,
            kind: row.get(1)?,
            wallet_address: row.get(2)?,
            session_id: row.get(3)?,
            tx_hash: row.get(4)?,
            operation_id: row.get(5)?,
            payload,
            created_at: row.get(7)?,
            chain_confirmed_at: row.get(8)?,
            chain_reflected_at: row.get(9)?,
            chain_last_checked_at: row.get(10)?,
        })
    }
}
