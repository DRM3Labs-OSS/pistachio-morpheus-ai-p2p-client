//! Write paths for the receipt store (open/link/close/backfill/cleanup).

use rusqlite::params;

use super::types::{ClosedReceipt, OpenedReceipt};
use super::ReceiptStore;

impl ReceiptStore {
    pub fn record_open(&self, r: &OpenedReceipt<'_>) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO session_receipts
             (session_id, chain_session_id, bid_id, provider, model_id, opened_at, opened_tx_hash,
              opened_block, price_per_second, stake_mor, ends_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(session_id) DO UPDATE SET
                chain_session_id = COALESCE(excluded.chain_session_id, session_receipts.chain_session_id),
                bid_id = excluded.bid_id,
                provider = excluded.provider,
                model_id = excluded.model_id,
                opened_at = excluded.opened_at,
                opened_tx_hash = excluded.opened_tx_hash,
                opened_block = COALESCE(excluded.opened_block, session_receipts.opened_block),
                price_per_second = excluded.price_per_second,
                stake_mor = excluded.stake_mor,
                ends_at = excluded.ends_at",
            params![
                r.session_id.to_lowercase(),
                r.chain_session_id.map(|s| s.to_lowercase()),
                r.bid_id.to_lowercase(),
                r.provider.to_lowercase(),
                r.model_id.to_lowercase(),
                r.opened_at as i64,
                r.opened_tx_hash,
                r.opened_block.map(|b| b as i64),
                r.price_per_second,
                r.stake_mor,
                r.ends_at as i64,
            ],
        )
        .map_err(|e| format!("Insert receipt failed: {e}"))?;
        Ok(())
    }

    pub fn link_chain_session_id(
        &self,
        opened_tx_hash: &str,
        chain_session_id: &str,
    ) -> Result<bool, String> {
        use rusqlite::OptionalExtension;
        let conn = self.conn.lock().unwrap();
        let existing: Option<Option<String>> = conn
            .query_row(
                "SELECT chain_session_id FROM session_receipts WHERE opened_tx_hash = ?1",
                params![opened_tx_hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("link lookup: {e}"))?;
        match existing {
            None => Ok(false),
            Some(Some(ref cur)) if cur.eq_ignore_ascii_case(chain_session_id) => Ok(false),
            Some(Some(ref cur)) => Err(format!(
                "chain_session_id conflict for tx {}: have {}, attempted to link {}",
                opened_tx_hash, cur, chain_session_id
            )),
            Some(None) => {
                conn.execute(
                    "UPDATE session_receipts SET chain_session_id = ?2 WHERE opened_tx_hash = ?1",
                    params![opened_tx_hash, chain_session_id.to_lowercase()],
                )
                .map_err(|e| format!("link update: {e}"))?;
                Ok(true)
            }
        }
    }

    pub fn record_close(&self, r: &ClosedReceipt<'_>) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        let changed = conn
            .execute(
                "UPDATE session_receipts
                 SET closed_at = ?2,
                     closed_tx_hash = ?3,
                     closed_block = COALESCE(?4, closed_block)
                 WHERE chain_session_id = ?1 AND closed_at IS NULL",
                params![
                    r.chain_session_id.to_lowercase(),
                    r.closed_at as i64,
                    r.closed_tx_hash,
                    r.closed_block.map(|b| b as i64),
                ],
            )
            .map_err(|e| format!("Update receipt failed: {e}"))?;
        Ok(changed > 0)
    }

    pub fn set_opened_block_if_unset(
        &self,
        opened_tx_hash: &str,
        block: u64,
    ) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE session_receipts
             SET opened_block = ?2
             WHERE opened_tx_hash = ?1 AND opened_block IS NULL",
            params![opened_tx_hash.to_lowercase(), block as i64],
        )
        .map_err(|e| format!("set_opened_block_if_unset: {e}"))?;
        Ok(())
    }

    pub fn delete_empty_model_receipts(&self) -> Result<u32, String> {
        let conn = self.conn.lock().unwrap();
        let deleted = conn
            .execute(
                "DELETE FROM session_receipts WHERE model_id IS NULL OR model_id = ''",
                [],
            )
            .map_err(|e| format!("Delete empty-model receipts failed: {e}"))?;
        if deleted > 0 {
            tracing::info!("Cleaned {} stale receipts with empty model_id", deleted);
        }
        Ok(deleted as u32)
    }
}
