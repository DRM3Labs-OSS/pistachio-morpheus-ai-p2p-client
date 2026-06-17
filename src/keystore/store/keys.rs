//! API-key CRUD: create, list, revoke, validate, and limit updates.

use rusqlite::params;

use super::records::ApiKeyRecord;
use super::KeyStore;

impl KeyStore {
    pub fn create_key_with_value(
        &self,
        key_value: &str,
        name: &str,
        group_id: Option<&str>,
        notes: Option<&str>,
        role: &str,
    ) -> Result<ApiKeyRecord, String> {
        self.create_key_internal(Some(key_value), name, group_id, notes, role)
    }

    pub fn create_key(
        &self,
        name: &str,
        group_id: Option<&str>,
        notes: Option<&str>,
        role: &str,
    ) -> Result<ApiKeyRecord, String> {
        self.create_key_internal(None, name, group_id, notes, role)
    }

    fn create_key_internal(
        &self,
        explicit_key: Option<&str>,
        name: &str,
        group_id: Option<&str>,
        notes: Option<&str>,
        role: &str,
    ) -> Result<ApiKeyRecord, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let id = uuid::Uuid::new_v4().to_string();
        let key = explicit_key
            .map(|k| k.to_string())
            .unwrap_or_else(Self::generate_key);
        let role = if role == "admin" {
            "admin"
        } else {
            "inference"
        };

        if let Some(gid) = group_id {
            let exists: bool = conn
                .query_row(
                    "SELECT COUNT(*) > 0 FROM groups WHERE id = ?1 OR name = ?1",
                    [gid],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Group lookup error: {e}"))?;
            if !exists {
                return Err(format!("Group not found: {gid}"));
            }
            let resolved_id: String = conn
                .query_row(
                    "SELECT id FROM groups WHERE id = ?1 OR name = ?1",
                    [gid],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Group resolve error: {e}"))?;

            conn.execute(
                "INSERT INTO api_keys (id, key, name, group_id, notes, role) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, key, name, resolved_id, notes, role],
            )
            .map_err(|e| format!("Insert error: {e}"))?;
        } else {
            conn.execute(
                "INSERT INTO api_keys (id, key, name, group_id, notes, role) VALUES (?1, ?2, ?3, NULL, ?4, ?5)",
                params![id, key, name, notes, role],
            )
            .map_err(|e| format!("Insert error: {e}"))?;
        }

        self.get_key_by_id(&conn, &id)
    }

    pub fn list_keys(
        &self,
        include_revoked: bool,
        group: Option<&str>,
    ) -> Result<Vec<ApiKeyRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut sql = format!(
            "SELECT {} FROM api_keys k LEFT JOIN groups g ON k.group_id = g.id WHERE 1=1",
            Self::KEY_SELECT
        );
        if !include_revoked {
            sql.push_str(" AND k.revoked_at IS NULL");
        }
        if group.is_some() {
            sql.push_str(" AND (g.name = ?1 OR k.group_id = ?1)");
        }
        sql.push_str(" ORDER BY k.created_at DESC");

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("Query error: {e}"))?;

        let rows = if let Some(g) = group {
            stmt.query_map([g], Self::row_to_record)
                .map_err(|e| format!("Query error: {e}"))?
                .collect::<Result<Vec<_>, _>>()
        } else {
            stmt.query_map([], Self::row_to_record)
                .map_err(|e| format!("Query error: {e}"))?
                .collect::<Result<Vec<_>, _>>()
        };

        rows.map_err(|e| format!("Row error: {e}"))
    }

    pub fn revoke_key(&self, key_or_name: &str) -> Result<ApiKeyRecord, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let affected = conn
            .execute(
                "UPDATE api_keys SET revoked_at = datetime('now') WHERE (key = ?1 OR name = ?1) AND revoked_at IS NULL",
                [key_or_name],
            )
            .map_err(|e| format!("Revoke error: {e}"))?;

        if affected == 0 {
            return Err(format!("No active key found matching: {key_or_name}"));
        }

        let sql = format!(
            "SELECT {} FROM api_keys k LEFT JOIN groups g ON k.group_id = g.id WHERE k.key = ?1 OR k.name = ?1 ORDER BY k.revoked_at DESC LIMIT 1",
            Self::KEY_SELECT
        );
        conn.query_row(&sql, [key_or_name], Self::row_to_record)
            .map_err(|e| format!("Fetch revoked key error: {e}"))
    }

    pub fn validate_key(&self, key: &str) -> Result<Option<ApiKeyRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let sql = format!(
            "SELECT {} FROM api_keys k LEFT JOIN groups g ON k.group_id = g.id WHERE k.key = ?1 AND k.revoked_at IS NULL",
            Self::KEY_SELECT
        );
        let record = conn.query_row(&sql, [key], Self::row_to_record);

        match record {
            Ok(rec) => {
                let _ = conn.execute(
                    "UPDATE api_keys SET last_used_at = datetime('now') WHERE id = ?1",
                    [&rec.id],
                );
                Ok(Some(rec))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(format!("Validate error: {e}")),
        }
    }

    pub fn update_key_limits(
        &self,
        key_id: &str,
        rpm: Option<i64>,
        rpd: Option<i64>,
        allowed_models: Option<&str>,
        max_tokens: Option<i64>,
        lane_quota: Option<i64>,
    ) -> Result<ApiKeyRecord, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE api_keys SET rate_limit_rpm = ?2, rate_limit_rpd = ?3, allowed_models = ?4, max_tokens_per_request = ?5, lane_quota = ?6 WHERE id = ?1",
            params![key_id, rpm, rpd, allowed_models, max_tokens, lane_quota],
        )
        .map_err(|e| format!("Update error: {e}"))?;

        self.get_key_by_id(&conn, key_id)
    }
}
