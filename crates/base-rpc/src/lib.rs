//! drm3-base-rpc — resilient Base-chain JSON-RPC failover pool.
//!
//! These are **Base mainnet RPC endpoints** (llamarpc, publicnode, alchemy,
//! infura, etc.). Morpheus happens to run on Base — that does not make this
//! crate "Morpheus-specific". Do not conflate it with the MOR RPC protocol,
//! which is direct TCP to inference providers.
//!
//! # Core model
//!
//! - An ordered, unbounded pool of endpoints (`RpcPoolConfig`).
//! - First-success-wins dispatch in priority order.
//! - Per-endpoint health state, exponential backoff, automatic demotion.
//! - Capability-based routing (skip endpoints that do not support a method).
//! - Metrics hook for request count, latency, error rate.
//! - Transport trait so any HTTP client can drive the pool. A `reqwest`-based
//!   default implementation ships behind the `reqwest-transport` feature.
//!
//! See the README for a usage example.

#![warn(clippy::all)]
#![deny(rust_2018_idioms)]

pub mod config;
pub mod error;
pub mod health;
pub mod metrics;
pub mod pool;
pub mod transport;

pub use config::{RpcCapability, RpcEndpoint, RpcPoolConfig};
pub use error::RpcError;
pub use health::{BackoffPolicy, EndpointHealth, EndpointStatus};
pub use metrics::{Metrics, NoopMetrics};
pub use pool::{PoolEntryStatus, RpcPool};
pub use transport::Transport;

#[cfg(feature = "reqwest-transport")]
pub use transport::ReqwestTransport;
