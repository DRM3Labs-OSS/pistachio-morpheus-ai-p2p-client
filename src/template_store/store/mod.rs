//! SQLite-backed staking template store: schema, open, save, and target load.
//!
//! Read paths (list/get) live in `lists`; deletion + preferences in `prefs`.

mod lists;
mod prefs;

use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::plan::{AllocationMode, PlanModelTarget, PlanTemplate};
use crate::store_base;

pub struct TemplateStore {
    pub(crate) conn: Mutex<Connection>,
    pub(crate) path: PathBuf,
}

impl TemplateStore {
    const SCHEMA: &'static str = "CREATE TABLE IF NOT EXISTS templates (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            mode TEXT NOT NULL DEFAULT 'fixed',
            grp TEXT NOT NULL DEFAULT '',
            is_stock INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS template_models (
            template_id TEXT NOT NULL,
            model_id TEXT NOT NULL,
            display_name TEXT NOT NULL,
            target_sessions INTEGER NOT NULL DEFAULT 1,
            allocation_percent REAL,
            mor_per_session REAL NOT NULL DEFAULT 20.0,
            priority INTEGER NOT NULL DEFAULT 0,
            min_sessions INTEGER,
            provider TEXT,
            provider_endpoint TEXT,
            PRIMARY KEY (template_id, model_id),
            FOREIGN KEY (template_id) REFERENCES templates(id) ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS preferences (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );";

    pub fn open() -> Result<Self, String> {
        let (conn, path) = store_base::open("pistachio.db")?;
        let c = conn.lock().unwrap();
        store_base::apply_pragmas(&c, &["journal_mode=WAL", "foreign_keys=ON"]);
        store_base::init_schema(&c, Self::SCHEMA)?;
        store_base::ensure_column(&c, "templates", "grp", "TEXT NOT NULL DEFAULT ''");
        store_base::ensure_column(&c, "template_models", "provider", "TEXT");
        store_base::ensure_column(&c, "template_models", "provider_endpoint", "TEXT");
        drop(c);
        Ok(Self { conn, path })
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn save_template(&self, tpl: &PlanTemplate, is_stock: bool) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let mode_str = match tpl.mode {
            AllocationMode::Fixed => "fixed",
            AllocationMode::Percentage => "percentage",
        };
        conn.execute(
            "INSERT OR REPLACE INTO templates (id, name, description, mode, grp, is_stock, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'))",
            params![tpl.id, tpl.name, tpl.description, mode_str, tpl.group, is_stock as i32],
        )
        .map_err(|e| format!("Insert template failed: {e}"))?;

        conn.execute(
            "DELETE FROM template_models WHERE template_id = ?1",
            params![tpl.id],
        )
        .map_err(|e| format!("Delete models failed: {e}"))?;

        for target in &tpl.targets {
            conn.execute(
                "INSERT INTO template_models
                 (template_id, model_id, display_name, target_sessions, allocation_percent, mor_per_session, priority, min_sessions, provider, provider_endpoint)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    tpl.id,
                    target.model_id,
                    target.display_name,
                    target.target_sessions,
                    target.allocation_percent,
                    target.mor_per_session,
                    target.priority,
                    target.min_sessions,
                    target.provider,
                    target.provider_endpoint,
                ],
            )
            .map_err(|e| format!("Insert model target failed: {e}"))?;
        }
        Ok(())
    }

    pub fn seed_stock_if_empty(&self, stock: &[PlanTemplate]) -> Result<usize, String> {
        let keep_ids: std::collections::HashSet<&str> =
            stock.iter().map(|t| t.id.as_str()).collect();
        // Prune retired stock templates (never touches user custom templates where is_stock = 0)
        {
            let conn = self.conn.lock().map_err(|e| format!("DB lock: {e}"))?;
            let existing_stock: Vec<String> = {
                let mut stmt = conn
                    .prepare("SELECT id FROM templates WHERE is_stock = 1")
                    .map_err(|e| format!("Prepare stock ids failed: {e}"))?;
                let rows: Vec<String> = stmt
                    .query_map([], |row| row.get(0))
                    .map_err(|e| format!("Query stock ids failed: {e}"))?
                    .filter_map(|r| r.ok())
                    .collect();
                rows
            };
            for id in existing_stock {
                if !keep_ids.contains(id.as_str()) {
                    let _ = conn.execute(
                        "DELETE FROM template_models WHERE template_id = ?1",
                        params![&id],
                    );
                    let _ = conn.execute(
                        "DELETE FROM templates WHERE id = ?1 AND is_stock = 1",
                        params![&id],
                    );
                }
            }
        }
        let mut updated = 0usize;
        for tpl in stock {
            self.save_template(tpl, true)?;
            updated += 1;
        }
        Ok(updated)
    }

    pub(super) fn load_targets(
        &self,
        conn: &Connection,
        template_id: &str,
    ) -> Result<Vec<PlanModelTarget>, String> {
        let mut stmt = conn
            .prepare(
                "SELECT model_id, display_name, target_sessions, allocation_percent,
                        mor_per_session, priority, min_sessions, provider, provider_endpoint
                 FROM template_models WHERE template_id = ?1 ORDER BY priority",
            )
            .map_err(|e| format!("Prepare targets failed: {e}"))?;
        let targets = stmt
            .query_map(params![template_id], |row| {
                Ok(PlanModelTarget {
                    model_id: row.get(0)?,
                    display_name: row.get(1)?,
                    target_sessions: row.get(2)?,
                    allocation_percent: row.get(3)?,
                    mor_per_session: row.get(4)?,
                    priority: row.get(5)?,
                    min_sessions: row.get(6)?,
                    provider: row.get(7)?,
                    provider_endpoint: row.get(8)?,
                })
            })
            .map_err(|e| format!("Query targets failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(targets)
    }
}
