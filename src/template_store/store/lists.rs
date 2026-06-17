//! Template read paths: list (all/stock/custom), get, and stock check.

use rusqlite::params;

use crate::plan::{AllocationMode, PlanTemplate};

use super::TemplateStore;

impl TemplateStore {
    pub fn list_all_templates(&self) -> Result<Vec<(PlanTemplate, bool)>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, name, description, mode, is_stock, COALESCE(grp, '') FROM templates ORDER BY is_stock DESC, grp, name")
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let rows: Vec<(String, String, String, String, bool, String)> = stmt
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get::<_, i32>(4)? != 0,
                    row.get(5)?,
                ))
            })
            .map_err(|e| format!("Query failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        let mut templates = Vec::new();
        for (id, name, description, mode, is_stock, group) in rows {
            let targets = self.load_targets(&conn, &id)?;
            templates.push((
                PlanTemplate {
                    id,
                    name,
                    description,
                    mode: if mode == "percentage" {
                        AllocationMode::Percentage
                    } else {
                        AllocationMode::Fixed
                    },
                    targets,
                    group,
                },
                is_stock,
            ));
        }
        Ok(templates)
    }

    pub fn list_stock_templates(&self) -> Result<Vec<PlanTemplate>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, name, description, mode, COALESCE(grp, '') FROM templates WHERE is_stock = 1 ORDER BY grp, name")
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let ids: Vec<(String, String, String, String, String)> = stmt
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .map_err(|e| format!("Query failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        let mut templates = Vec::new();
        for (id, name, description, mode, group) in ids {
            let targets = self.load_targets(&conn, &id)?;
            templates.push(PlanTemplate {
                id,
                name,
                description,
                mode: if mode == "percentage" {
                    AllocationMode::Percentage
                } else {
                    AllocationMode::Fixed
                },
                targets,
                group,
            });
        }
        Ok(templates)
    }

    pub fn is_stock(&self, id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT is_stock FROM templates WHERE id = ?1",
            params![id],
            |row| row.get::<_, i32>(0),
        )
        .map(|v| v != 0)
        .map_err(|e| format!("is_stock query failed: {e}"))
    }

    pub fn list_custom_templates(&self) -> Result<Vec<PlanTemplate>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, name, description, mode FROM templates WHERE is_stock = 0 ORDER BY name")
            .map_err(|e| format!("Prepare failed: {e}"))?;
        let ids: Vec<(String, String, String, String)> = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(|e| format!("Query failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        let mut templates = Vec::new();
        for (id, name, description, mode) in ids {
            let targets = self.load_targets(&conn, &id)?;
            templates.push(PlanTemplate {
                id,
                name,
                description,
                mode: if mode == "percentage" {
                    AllocationMode::Percentage
                } else {
                    AllocationMode::Fixed
                },
                targets,
                group: String::new(),
            });
        }
        Ok(templates)
    }

    pub fn get_template(&self, id: &str) -> Result<Option<PlanTemplate>, String> {
        let conn = self.conn.lock().unwrap();
        let result: Option<(String, String, String, String)> = conn
            .query_row(
                "SELECT id, name, description, mode FROM templates WHERE id = ?1",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .ok();

        match result {
            Some((id, name, description, mode)) => {
                let targets = self.load_targets(&conn, &id)?;
                Ok(Some(PlanTemplate {
                    id,
                    name,
                    description,
                    mode: if mode == "percentage" {
                        AllocationMode::Percentage
                    } else {
                        AllocationMode::Fixed
                    },
                    targets,
                    group: String::new(),
                }))
            }
            None => Ok(None),
        }
    }
}
