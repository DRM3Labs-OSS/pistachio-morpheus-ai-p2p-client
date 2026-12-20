use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Mutex;

pub fn open(db_file: &str) -> Result<(Mutex<Connection>, PathBuf), String> {
    let dir = dirs::home_dir()
        .ok_or("No home directory")?
        .join(".pistachio");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create data dir: {e}"))?;
    let path = dir.join(db_file);
    let conn = Connection::open(&path).map_err(|e| format!("Failed to open {db_file}: {e}"))?;
    Ok((Mutex::new(conn), path))
}

pub fn open_at(
    dir: &std::path::Path,
    db_file: &str,
) -> Result<(Mutex<Connection>, PathBuf), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create dir: {e}"))?;
    let path = dir.join(db_file);
    let conn = Connection::open(&path).map_err(|e| format!("Failed to open {db_file}: {e}"))?;
    Ok((Mutex::new(conn), path))
}

pub fn apply_pragmas(conn: &Connection, pragmas: &[&str]) {
    for pragma in pragmas {
        let _ = conn.execute_batch(&format!("PRAGMA {pragma};"));
    }
}

pub fn init_schema(conn: &Connection, sql: &str) -> Result<(), String> {
    conn.execute_batch(sql)
        .map_err(|e| format!("Schema init failed: {e}"))
}

pub fn ensure_column(conn: &Connection, table: &str, column: &str, definition: &str) {
    let _ = conn.execute_batch(&format!(
        "ALTER TABLE {table} ADD COLUMN {column} {definition}"
    ));
}

pub fn migrate(conn: &Connection, target: u32, migrations: &[(u32, &str)]) -> Result<(), String> {
    let current: u32 = conn
        .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
        .map_err(|e| format!("read user_version: {e}"))? as u32;
    for (version, sql) in migrations {
        if *version >= current && *version < target {
            conn.execute_batch(sql)
                .map_err(|e| format!("migration v{version}: {e}"))?;
        }
    }
    conn.execute_batch(&format!("PRAGMA user_version = {target};"))
        .map_err(|e| format!("set user_version: {e}"))
}
