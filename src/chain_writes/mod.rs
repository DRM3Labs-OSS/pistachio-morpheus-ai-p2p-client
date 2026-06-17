//! Durable ledger of on-chain writes Pistachio has made.
//!
//! Every successful tx Pistachio broadcasts records a row here in the
//! SAME code path that accepted the receipt, *before* we wait for chain
//! to index it. This is the durability invariant from
//! docs/knowledge/drm3-platform/chain.md:
//! if pistachio serve dies mid-settle, the receipt is not lost.
//!
//! The reconciliation worker reads this table to answer "what have we
//! written that chain has not yet reflected?" — on boot, on a timer,
//! and on demand for the diagnostic report.
//!
//! Rows are never deleted. They are the audit trail.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::store_base;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChainWriteKind {
    StakeSession,
    CloseSingle,
    WithdrawStakes,
}

impl ChainWriteKind {
    fn as_str(&self) -> &'static str {
        match self {
            ChainWriteKind::StakeSession => "stake_session",
            ChainWriteKind::CloseSingle => "close_single",
            ChainWriteKind::WithdrawStakes => "withdraw_stakes",
        }
    }
    pub fn parse(s: &str) -> Option<ChainWriteKind> {
        match s {
            "stake_session" => Some(ChainWriteKind::StakeSession),
            "close_single" => Some(ChainWriteKind::CloseSingle),
            "withdraw_stakes" => Some(ChainWriteKind::WithdrawStakes),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainWrite {
    pub id: String,
    pub kind: String,
    pub wallet_address: String,
    pub session_id: Option<String>,
    pub tx_hash: String,
    pub operation_id: Option<String>,
    pub payload: Option<serde_json::Value>,
    pub created_at: String,
    pub chain_confirmed_at: Option<String>,
    pub chain_reflected_at: Option<String>,
    pub chain_last_checked_at: Option<String>,
}

mod queries;
#[cfg(test)]
mod tests;

pub struct ChainWriteStore {
    pub(super) conn: Mutex<Connection>,
    #[allow(dead_code)]
    path: PathBuf,
}

impl ChainWriteStore {
    pub fn open() -> Result<Self, String> {
        let (conn, path) = store_base::open("pistachio.db")?;
        let c = conn.lock().unwrap();
        Self::init(&c)?;
        drop(c);
        Ok(Self { conn, path })
    }

    #[cfg(test)]
    pub fn open_at(path: PathBuf) -> Result<Self, String> {
        let c = Connection::open(&path).map_err(|e| format!("Failed to open: {e}"))?;
        Self::init(&c)?;
        Ok(Self {
            conn: Mutex::new(c),
            path,
        })
    }

    const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS chain_writes (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            wallet_address TEXT NOT NULL,
            session_id TEXT,
            tx_hash TEXT NOT NULL,
            operation_id TEXT,
            payload TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            chain_confirmed_at TEXT,
            chain_reflected_at TEXT,
            chain_last_checked_at TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_chain_writes_unreflected
          ON chain_writes(chain_reflected_at);
        CREATE INDEX IF NOT EXISTS idx_chain_writes_wallet_created
          ON chain_writes(wallet_address, created_at DESC);";

    fn init(conn: &Connection) -> Result<(), String> {
        store_base::apply_pragmas(conn, &["journal_mode=WAL", "foreign_keys=ON"]);
        store_base::init_schema(conn, Self::SCHEMA)
    }

    /// Record a successful on-chain write. Called immediately after tx receipt,
    /// before any chain wait. Returns the ULID of the new row.
    pub fn record(
        &self,
        kind: ChainWriteKind,
        wallet: &str,
        session_id: Option<&str>,
        tx_hash: &str,
        operation_id: Option<&str>,
        payload: Option<&serde_json::Value>,
    ) -> Result<String, String> {
        let id = ulid::Ulid::new().to_string();
        let payload_str = match payload {
            Some(v) => Some(serde_json::to_string(v).map_err(|e| format!("payload encode: {e}"))?),
            None => None,
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO chain_writes
             (id, kind, wallet_address, session_id, tx_hash, operation_id, payload,
              chain_confirmed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))",
            params![
                id,
                kind.as_str(),
                wallet,
                session_id,
                tx_hash,
                operation_id,
                payload_str,
            ],
        )
        .map_err(|e| format!("Insert chain_write failed: {e}"))?;
        Ok(id)
    }

    /// Mark a write as reflected by chain. Also updates last_checked.
    pub fn mark_reflected(&self, id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        let changed = conn
            .execute(
                "UPDATE chain_writes
                 SET chain_reflected_at = datetime('now'),
                     chain_last_checked_at = datetime('now')
                 WHERE id = ?1 AND chain_reflected_at IS NULL",
                params![id],
            )
            .map_err(|e| format!("Update failed: {e}"))?;
        Ok(changed > 0)
    }

    /// Touch last_checked without marking reflected (we checked but chain
    /// still disagrees). Used to age stuck writes for escalation.
    pub fn touch_checked(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE chain_writes
             SET chain_last_checked_at = datetime('now')
             WHERE id = ?1",
            params![id],
        )
        .map_err(|e| format!("Update failed: {e}"))?;
        Ok(())
    }

}
