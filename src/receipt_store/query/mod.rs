use rusqlite::params;

use super::schema::{ReceiptStore, SessionReceipt};

impl ReceiptStore {
    pub fn list_open(&self) -> Result<Vec<SessionReceipt>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT session_id, bid_id, provider, model_id, opened_at, opened_tx_hash,
                        opened_block, chain_session_id, closed_at, closed_tx_hash, closed_block,
                        price_per_second, stake_mor, ends_at
                 FROM session_receipts
                 WHERE closed_at IS NULL
                 ORDER BY opened_at DESC",
            )
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows = stmt
            .query_map([], Self::row_to_receipt)
            .map_err(|e| format!("Query failed: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Row decode: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_all(&self, limit: u32) -> Result<Vec<SessionReceipt>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT session_id, bid_id, provider, model_id, opened_at, opened_tx_hash,
                        opened_block, chain_session_id, closed_at, closed_tx_hash, closed_block,
                        price_per_second, stake_mor, ends_at
                 FROM session_receipts
                 ORDER BY opened_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows = stmt
            .query_map(params![limit as i64], Self::row_to_receipt)
            .map_err(|e| format!("Query failed: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Row decode: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_expired(&self, now: u64) -> Result<Vec<SessionReceipt>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT session_id, bid_id, provider, model_id, opened_at, opened_tx_hash,
                        opened_block, chain_session_id, closed_at, closed_tx_hash, closed_block,
                        price_per_second, stake_mor, ends_at
                 FROM session_receipts
                 WHERE closed_at IS NULL AND ends_at > 0 AND ends_at <= ?1
                 ORDER BY ends_at ASC",
            )
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows = stmt
            .query_map(params![now as i64], Self::row_to_receipt)
            .map_err(|e| format!("Query failed: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Row decode: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_active(&self, now: u64) -> Result<Vec<SessionReceipt>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT session_id, bid_id, provider, model_id, opened_at, opened_tx_hash,
                        opened_block, chain_session_id, closed_at, closed_tx_hash, closed_block,
                        price_per_second, stake_mor, ends_at
                 FROM session_receipts
                 WHERE closed_at IS NULL AND (ends_at = 0 OR ends_at > ?1)
                 ORDER BY opened_at DESC",
            )
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows = stmt
            .query_map(params![now as i64], Self::row_to_receipt)
            .map_err(|e| format!("Query failed: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Row decode: {e}"))?);
        }
        Ok(out)
    }

    pub fn max_opened_block(&self) -> Result<u64, String> {
        let conn = self.conn.lock().unwrap();
        let n: Option<i64> = conn
            .query_row(
                "SELECT MAX(opened_block) FROM session_receipts",
                [],
                |row| row.get(0),
            )
            .ok()
            .flatten();
        Ok(n.unwrap_or(0) as u64)
    }
}

#[cfg(test)]
mod tests;
