//! Group CRUD for the gateway key store.

use rusqlite::params;

use super::records::GroupRecord;
use super::KeyStore;

impl KeyStore {
    pub fn create_group(&self, name: &str, notes: Option<&str>) -> Result<GroupRecord, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let id = uuid::Uuid::new_v4().to_string();

        conn.execute(
            "INSERT INTO groups (id, name, notes) VALUES (?1, ?2, ?3)",
            params![id, name, notes],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                format!("Group already exists: {name}")
            } else {
                format!("Insert error: {e}")
            }
        })?;

        Ok(GroupRecord {
            id,
            name: name.to_string(),
            notes: notes.map(|s| s.to_string()),
            created_at: chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            key_count: 0,
        })
    }

    pub fn list_groups(&self) -> Result<Vec<GroupRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT g.id, g.name, g.notes, g.created_at,
                        (SELECT COUNT(*) FROM api_keys k WHERE k.group_id = g.id AND k.revoked_at IS NULL)
                 FROM groups g ORDER BY g.created_at DESC",
            )
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(GroupRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    notes: row.get(2)?,
                    created_at: row.get(3)?,
                    key_count: row.get(4)?,
                })
            })
            .map_err(|e| format!("Query error: {e}"))?
            .collect::<Result<Vec<_>, _>>();

        rows.map_err(|e| format!("Row error: {e}"))
    }
}
