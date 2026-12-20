//! Session (stake) management.
//!
//! Each session = 1 stake = 1 concurrent lane to that model.
//!
//! Sessions are loaded once at startup from smart contracts on Base,
//! then refreshed in the background. No per-command chain queries.

#[cfg(feature = "serve")]
pub mod claims;
#[cfg(feature = "serve")]
mod claims_query;
#[cfg(feature = "serve")]
mod claims_release;
pub mod inflight;
mod load;
pub mod manager;
mod manager_guards;
mod merge;
pub mod metrics;
pub mod pool;
mod pool_load;
#[cfg(feature = "serve")]
pub mod reconcile;
#[cfg(feature = "serve")]
mod reconcile_apply;
#[cfg(feature = "serve")]
mod reconcile_rpc;
mod refresh;
mod refresh_actions;
pub mod types;

pub use inflight::{InFlightGuard, InFlightTracker};
pub use manager::{
    BackgroundRefreshHandle, ReclaimMode, SessionManager, SessionManagerStats, SessionReleaseGuard,
};
pub use pool::SessionPool;
pub use types::{ExpiredSession, Session, SessionData, SessionSource};
