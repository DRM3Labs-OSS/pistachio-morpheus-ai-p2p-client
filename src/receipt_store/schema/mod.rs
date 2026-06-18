//! Receipt store schema, open/migrate, and read paths.
//!
//! Record types live in `types`; write paths in `writes`. List/query reads
//! live in the sibling `query` module.

mod types;
mod writes;

pub use types::{ClosedReceipt, OpenedReceipt, SessionReceipt};

use rusqlite::{params, Connection, OptionalExtension};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::store_base;

pub struct ReceiptStore {
    pub(crate) conn: Mutex<Connection>,
    #[allow(dead_code)]
    pub(crate) path: PathBuf,
}

impl ReceiptStore {
    const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS session_receipts (
            session_id TEXT PRIMARY KEY,
            bid_id TEXT NOT NULL DEFAULT '',
            provider TEXT NOT NULL DEFAULT '',
            model_id TEXT NOT NULL DEFAULT '',
            opened_at INTEGER NOT NULL DEFAULT 0,
            opened_tx_hash TEXT NOT NULL DEFAULT '',
            opened_block INTEGER,
            chain_session_id TEXT,
            closed_at INTEGER,
            closed_tx_hash TEXT,
            closed_block INTEGER,
            price_per_second TEXT NOT NULL DEFAULT '0',
            stake_mor TEXT NOT NULL DEFAULT '0',
            ends_at INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_receipts_open
          ON session_receipts(closed_at) WHERE closed_at IS NULL;
        CREATE INDEX IF NOT EXISTS idx_receipts_ends_at
          ON session_receipts(ends_at);
        CREATE INDEX IF NOT EXISTS idx_receipts_opened_block
          ON session_receipts(opened_block);";

    const MIGRATION_V0: &'static str =
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_receipts_chain_session
             ON session_receipts(chain_session_id)
             WHERE chain_session_id IS NOT NULL;
         BEGIN;
         UPDATE session_receipts AS rich
            SET chain_session_id = sparse.session_id
           FROM session_receipts AS sparse
          WHERE rich.opened_tx_hash = sparse.opened_tx_hash
            AND rich.session_id = rich.opened_tx_hash
            AND sparse.session_id != sparse.opened_tx_hash
            AND (rich.bid_id != '' OR rich.model_id != '')
            AND (sparse.bid_id = '' AND sparse.model_id = '')
            AND rich.chain_session_id IS NULL;
         DELETE FROM session_receipts
          WHERE session_id != opened_tx_hash
            AND bid_id = '' AND model_id = ''
            AND EXISTS (
              SELECT 1 FROM session_receipts r2
               WHERE r2.opened_tx_hash = session_receipts.opened_tx_hash
                 AND r2.chain_session_id = session_receipts.session_id
            );
         UPDATE session_receipts
            SET chain_session_id = session_id
          WHERE chain_session_id IS NULL
            AND session_id != opened_tx_hash;
         COMMIT;";

    pub fn open() -> Result<Self, String> {
        let (conn, path) = store_base::open("pistachio.db")?;
        let c = conn.lock().unwrap();
        Self::init(&c)?;
        drop(c);
        Ok(Self { conn, path })
    }

    pub fn open_at(path: PathBuf) -> Result<Self, String> {
        let c = Connection::open(&path).map_err(|e| format!("Failed to open: {e}"))?;
        Self::init(&c)?;
        Ok(Self {
            conn: Mutex::new(c),
            path,
        })
    }

    fn init(conn: &Connection) -> Result<(), String> {
        store_base::apply_pragmas(conn, &["journal_mode=WAL", "foreign_keys=ON"]);
        store_base::init_schema(conn, Self::SCHEMA)?;
        store_base::ensure_column(conn, "session_receipts", "chain_session_id", "TEXT");
        store_base::migrate(conn, 1, &[(0, Self::MIGRATION_V0)])
    }

    pub fn get_by_tx_hash(&self, tx_hash: &str) -> Result<Option<SessionReceipt>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            concat_select_sql!("opened_tx_hash"),
            params![tx_hash],
            Self::row_to_receipt,
        )
        .optional()
        .map_err(|e| format!("Get by tx_hash failed: {e}"))
    }

    pub fn get_by_chain_session_id(
        &self,
        chain_session_id: &str,
    ) -> Result<Option<SessionReceipt>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            concat_select_sql!("chain_session_id"),
            params![chain_session_id.to_lowercase()],
            Self::row_to_receipt,
        )
        .optional()
        .map_err(|e| format!("Get by chain_session_id failed: {e}"))
    }

    pub fn get(&self, session_id: &str) -> Result<Option<SessionReceipt>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            Self::SELECT_SQL,
            params![session_id.to_lowercase()],
            Self::row_to_receipt,
        )
        .optional()
        .map_err(|e| format!("Get receipt failed: {e}"))
    }

    pub fn count(&self) -> Result<u32, String> {
        let conn = self.conn.lock().unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM session_receipts", [], |row| {
                row.get(0)
            })
            .map_err(|e| format!("Count failed: {e}"))?;
        Ok(n as u32)
    }

    pub(crate) const SELECT_SQL: &'static str =
        "SELECT session_id, bid_id, provider, model_id, opened_at, opened_tx_hash,
                opened_block, chain_session_id, closed_at, closed_tx_hash, closed_block,
                price_per_second, stake_mor, ends_at
         FROM session_receipts WHERE session_id = ?1";

    pub(crate) fn row_to_receipt(row: &rusqlite::Row) -> rusqlite::Result<SessionReceipt> {
        let opened_at: i64 = row.get(4)?;
        let opened_block: Option<i64> = row.get(6)?;
        let chain_session_id: Option<String> = row.get(7)?;
        let closed_at: Option<i64> = row.get(8)?;
        let closed_block: Option<i64> = row.get(10)?;
        let ends_at: i64 = row.get(13)?;
        Ok(SessionReceipt {
            session_id: row.get(0)?,
            bid_id: row.get(1)?,
            provider: row.get(2)?,
            model_id: row.get(3)?,
            opened_at: opened_at as u64,
            opened_tx_hash: row.get(5)?,
            opened_block: opened_block.map(|b| b as u64),
            chain_session_id,
            closed_at: closed_at.map(|v| v as u64),
            closed_tx_hash: row.get(9)?,
            closed_block: closed_block.map(|b| b as u64),
            price_per_second: row.get(11)?,
            stake_mor: row.get(12)?,
            ends_at: ends_at as u64,
        })
    }
}

macro_rules! concat_select_sql {
    ($where_col:literal) => {
        concat!(
            "SELECT session_id, bid_id, provider, model_id, opened_at, opened_tx_hash,",
            "       opened_block, chain_session_id, closed_at, closed_tx_hash, closed_block,",
            "       price_per_second, stake_mor, ends_at",
            " FROM session_receipts WHERE ",
            $where_col,
            " = ?1"
        )
    };
}
use concat_select_sql;
