//! SQLite-backed gateway key store: schema, open, and shared row helpers.
//!
//! Key CRUD lives in `keys`, group CRUD in `groups`, record types in
//! `records`. All extend `KeyStore` or are re-exported here.

mod groups;
mod keys;
mod records;

pub use records::{ApiKeyRecord, GroupRecord, KeyUsageStats, UsageEntry};

use rand::Rng;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::store_base;

pub struct KeyStore {
    pub(crate) conn: Mutex<Connection>,
    path: PathBuf,
}

impl KeyStore {
    const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS groups (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            notes TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS api_keys (
            id TEXT PRIMARY KEY,
            key TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            group_id TEXT,
            notes TEXT,
            role TEXT NOT NULL DEFAULT 'inference',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            last_used_at TEXT,
            revoked_at TEXT,
            rate_limit_rpm INTEGER,
            rate_limit_rpd INTEGER,
            allowed_models TEXT,
            max_tokens_per_request INTEGER,
            FOREIGN KEY (group_id) REFERENCES groups(id)
        );

        CREATE INDEX IF NOT EXISTS idx_api_keys_key ON api_keys(key);
        CREATE INDEX IF NOT EXISTS idx_api_keys_group ON api_keys(group_id);

        CREATE TABLE IF NOT EXISTS key_usage_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            key_id TEXT NOT NULL,
            timestamp TEXT NOT NULL DEFAULT (datetime('now')),
            model TEXT,
            tokens INTEGER,
            latency_ms INTEGER,
            status INTEGER NOT NULL DEFAULT 200
        );

        CREATE INDEX IF NOT EXISTS idx_usage_key_ts ON key_usage_log(key_id, timestamp);";

    pub fn open() -> Result<Self, String> {
        let (conn, path) = store_base::open("keys.db")?;
        let c = conn.lock().unwrap();
        store_base::apply_pragmas(&c, &["journal_mode=WAL"]);
        store_base::init_schema(&c, Self::SCHEMA)?;

        store_base::ensure_column(&c, "api_keys", "rate_limit_rpm", "INTEGER");
        store_base::ensure_column(&c, "api_keys", "rate_limit_rpd", "INTEGER");
        store_base::ensure_column(&c, "api_keys", "allowed_models", "TEXT");
        store_base::ensure_column(&c, "api_keys", "max_tokens_per_request", "INTEGER");
        store_base::ensure_column(&c, "api_keys", "lane_quota", "INTEGER");
        store_base::ensure_column(&c, "key_usage_log", "source", "TEXT");

        drop(c);
        let store = Self { conn, path };

        if store.active_key_count().unwrap_or(0) == 0 {
            let env_key = std::env::var("GATEWAY_API_KEY")
                .ok()
                .filter(|k| !k.is_empty());
            match if let Some(ref key) = env_key {
                store.create_key_with_value(
                    key,
                    "Default",
                    None,
                    Some("From GATEWAY_API_KEY env var"),
                    "admin",
                )
            } else {
                store.create_key(
                    "Default",
                    None,
                    Some("Auto-generated on first run"),
                    "admin",
                )
            } {
                Ok(record) => {
                    eprintln!(
                        "  API key: {}...{}{}",
                        &record.key[..8],
                        &record.key[record.key.len() - 4..],
                        if env_key.is_some() {
                            " (from env)"
                        } else {
                            " (auto-generated)"
                        }
                    );
                }
                Err(e) => eprintln!("  Warning: could not create default key: {e}"),
            }
        }

        Ok(store)
    }

    pub fn db_path(&self) -> &PathBuf {
        &self.path
    }

    fn generate_key() -> String {
        let mut bytes = [0u8; 12];
        rand::thread_rng().fill(&mut bytes);
        format!("pst_{}", hex::encode(bytes))
    }

    pub(crate) const KEY_SELECT: &'static str =
        "k.id, k.key, k.name, k.group_id, g.name, k.notes, k.role, k.created_at, k.last_used_at, k.revoked_at, k.rate_limit_rpm, k.rate_limit_rpd, k.allowed_models, k.max_tokens_per_request, k.lane_quota";

    pub(crate) fn row_to_record(row: &rusqlite::Row) -> rusqlite::Result<ApiKeyRecord> {
        Ok(ApiKeyRecord {
            id: row.get(0)?,
            key: row.get(1)?,
            name: row.get(2)?,
            group_id: row.get(3)?,
            group_name: row.get(4)?,
            notes: row.get(5)?,
            role: row.get(6)?,
            created_at: row.get(7)?,
            last_used_at: row.get(8)?,
            revoked_at: row.get(9)?,
            rate_limit_rpm: row.get(10)?,
            rate_limit_rpd: row.get(11)?,
            allowed_models: row.get(12)?,
            max_tokens_per_request: row.get(13)?,
            lane_quota: row.get(14)?,
        })
    }

    pub(crate) fn get_key_by_id(
        &self,
        conn: &Connection,
        id: &str,
    ) -> Result<ApiKeyRecord, String> {
        let sql = format!(
            "SELECT {} FROM api_keys k LEFT JOIN groups g ON k.group_id = g.id WHERE k.id = ?1",
            Self::KEY_SELECT
        );
        conn.query_row(&sql, [id], Self::row_to_record)
            .map_err(|e| format!("Key not found: {e}"))
    }

    pub fn active_key_count(&self) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT COUNT(*) FROM api_keys WHERE revoked_at IS NULL",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Count error: {e}"))
    }
}
