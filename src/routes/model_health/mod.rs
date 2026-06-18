//! Model health API routes — trace, timeseries, histogram.

mod admin;
mod read;

pub use admin::{clear_health, compact, delete_run, flush, record_results};
pub use read::{get_histogram, get_model_history, get_stats, get_summary, get_timeseries};
