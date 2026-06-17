//! Database management endpoints.
//!
//! Provides stats, export, table-level clear, and full purge of the local
//! `~/.pistachio/pistachio.db` SQLite database.

mod mutate;
mod read;

pub use mutate::{clear_table, purge, rebuild_session_cache};
pub use read::{export, stats};

/// Allowed table names for clear operations. Prevents SQL injection by
/// only permitting tables we own inside pistachio.db.
pub(super) const ALLOWED_TABLES: &[&str] = &[
    "session_receipts",
    "session_meta",
    "staking_templates",
    "staking_preferences",
    "chain_writes",
    "model_health",
    "model_health_timeseries",
    "model_health_histogram",
];

pub(super) fn db_path() -> std::path::PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".pistachio")
        .join("pistachio.db")
}
