//! Template deletion/reset and the preferences key-value store.

use rusqlite::params;

use crate::plan::PlanTemplate;

use super::TemplateStore;

impl TemplateStore {
    pub fn delete_template(&self, id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        let rows = conn
            .execute(
                "DELETE FROM templates WHERE id = ?1 AND is_stock = 0",
                params![id],
            )
            .map_err(|e| format!("Delete failed: {e}"))?;
        Ok(rows > 0)
    }

    pub fn delete_all(&self) -> Result<usize, String> {
        let conn = self.conn.lock().unwrap();
        let rows = conn
            .execute("DELETE FROM templates", [])
            .map_err(|e| format!("Delete templates failed: {e}"))?;
        conn.execute("DELETE FROM preferences", [])
            .map_err(|e| format!("Delete preferences failed: {e}"))?;
        Ok(rows)
    }

    pub fn reset_with_stock(&self, stock: &[PlanTemplate]) -> Result<usize, String> {
        self.delete_all()?;
        for tpl in stock {
            self.save_template(tpl, true)?;
        }
        Ok(stock.len())
    }

    pub fn get_pref(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT value FROM preferences WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .ok()
        .map_or(Ok(None), |v| Ok(Some(v)))
    }

    pub fn set_pref(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO preferences (key, value) VALUES (?1, ?2)",
            params![key, value],
        )
        .map_err(|e| format!("Set pref failed: {e}"))?;
        Ok(())
    }

    pub fn all_prefs(&self) -> Result<Vec<(String, String)>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT key, value FROM preferences ORDER BY key")
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let prefs = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| format!("Query failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(prefs)
    }
}
