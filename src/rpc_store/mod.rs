//! SQLite-backed Base RPC configuration store.
//!
//! Persists the user's RPC endpoint list in ~/.pistachio/pistachio.db so the
//! settings survive restarts. Same DB file as the template store and keystore
//! (`pistachio.db` in the user's `.pistachio` directory).
//!
//! Schema:
//!
//! ```sql
//! CREATE TABLE rpc_endpoints (
//!     id INTEGER PRIMARY KEY AUTOINCREMENT,
//!     url TEXT NOT NULL UNIQUE,
//!     label TEXT,
//!     priority INTEGER NOT NULL DEFAULT 0,
//!     capabilities TEXT NOT NULL DEFAULT '[]',  -- JSON array
//!     max_rps INTEGER,
//!     created_at TEXT NOT NULL DEFAULT (datetime('now')),
//!     updated_at TEXT NOT NULL DEFAULT (datetime('now'))
//! );
//! ```

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::store_base;
use drm3_rpc_pool::{RpcCapability, RpcEndpoint, RpcPoolConfig};

/// Single stored RPC endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredRpcEndpoint {
    /// Primary key. Absent on inserts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub capabilities: Vec<RpcCapability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rps: Option<u32>,
}

impl From<StoredRpcEndpoint> for RpcEndpoint {
    fn from(s: StoredRpcEndpoint) -> Self {
        RpcEndpoint {
            label: s.label,
            priority: s.priority,
            capabilities: s.capabilities,
            max_rps: s.max_rps,
            ..RpcEndpoint::new(s.url)
        }
    }
}

/// SQLite-backed RPC settings store.
pub struct RpcStore {
    conn: Mutex<Connection>,
    #[allow(dead_code)]
    path: PathBuf,
}

impl RpcStore {
    pub fn open() -> Result<Self, String> {
        let (conn, path) = store_base::open("pistachio.db")?;
        let c = conn.lock().unwrap();
        store_base::init_schema(&c, Self::SCHEMA)?;
        drop(c);
        Ok(Self { conn, path })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let c = Connection::open_in_memory().map_err(|e| format!("Failed to open memory: {e}"))?;
        store_base::init_schema(&c, Self::SCHEMA)?;
        Ok(Self {
            conn: Mutex::new(c),
            path: PathBuf::from(":memory:"),
        })
    }

    const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS rpc_endpoints (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            url TEXT NOT NULL UNIQUE,
            label TEXT,
            priority INTEGER NOT NULL DEFAULT 0,
            capabilities TEXT NOT NULL DEFAULT '[]',
            max_rps INTEGER,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );";

    /// List every stored endpoint in priority order (ties broken by id).
    pub fn list(&self) -> Result<Vec<StoredRpcEndpoint>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, url, label, priority, capabilities, max_rps \
                 FROM rpc_endpoints \
                 ORDER BY priority ASC, id ASC",
            )
            .map_err(|e| format!("prepare failed: {e}"))?;
        let rows = stmt
            .query_map([], Self::row_to_endpoint)
            .map_err(|e| format!("query failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    /// Replace the stored list with the supplied one (atomic: wipe and
    /// re-insert). This matches how the settings UI saves: user reorders the
    /// list and clicks save.
    pub fn replace_all(&self, endpoints: &[StoredRpcEndpoint]) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|e| format!("tx begin failed: {e}"))?;
        tx.execute("DELETE FROM rpc_endpoints", [])
            .map_err(|e| format!("delete failed: {e}"))?;
        for ep in endpoints {
            let caps_json = serde_json::to_string(&ep.capabilities).unwrap_or_else(|_| "[]".into());
            tx.execute(
                "INSERT INTO rpc_endpoints (url, label, priority, capabilities, max_rps) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![ep.url, ep.label, ep.priority, caps_json, ep.max_rps,],
            )
            .map_err(|e| format!("insert failed: {e}"))?;
        }
        tx.commit().map_err(|e| format!("commit failed: {e}"))?;
        Ok(())
    }

    /// Delete every endpoint. The next call to `load_pool_config` will fall
    /// back to env + crate default.
    pub fn clear(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM rpc_endpoints", [])
            .map_err(|e| format!("delete failed: {e}"))?;
        Ok(())
    }

    /// Is the table empty?
    pub fn is_empty(&self) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM rpc_endpoints", [], |r| r.get(0))
            .map_err(|e| format!("count failed: {e}"))?;
        Ok(count == 0)
    }

    /// Build a `RpcPoolConfig` from the stored rows. Returns `None` if the
    /// store is empty, so callers can fall through to env / default.
    pub fn load_pool_config(&self) -> Result<Option<RpcPoolConfig>, String> {
        let rows = self.list()?;
        if rows.is_empty() {
            return Ok(None);
        }
        let endpoints = rows.into_iter().map(RpcEndpoint::from).collect();
        Ok(Some(RpcPoolConfig {
            endpoints,
            ..Default::default()
        }))
    }

    fn row_to_endpoint(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredRpcEndpoint> {
        let caps_json: String = row.get::<_, Option<String>>(4)?.unwrap_or_default();
        let capabilities: Vec<RpcCapability> = serde_json::from_str(&caps_json).unwrap_or_default();
        Ok(StoredRpcEndpoint {
            id: row.get(0)?,
            url: row.get(1)?,
            label: row.get(2)?,
            priority: row.get::<_, i64>(3)? as u32,
            capabilities,
            max_rps: row.get::<_, Option<i64>>(5)?.map(|v| v as u32),
        })
    }
}

#[cfg(test)]
mod tests;
