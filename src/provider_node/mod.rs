//! Morpheus Provider Node — proxy any OpenAI-compatible API onto the Morpheus
//! P2P inference network directly from Pistachio.
//!
//! ## Modules
//! - [`config`] — `provider.toml` loader, `${ENV_VAR}` expansion, route matching
//! - [`protocol`] — Go-compatible ECDSA verification + Base Diamond ABI encoding
//! - [`sessions`] — On-chain session verification & per-session TTFT/TPS tracking
//! - [`upstream`] — OpenAI-compatible `/chat/completions` streaming & buffered proxy
//! - [`server`] — MOR-RPC TCP listener + optional HTTP `/health` & `/status`
//! - [`onchain`] — Read-only status & Base Diamond registration/bid management

pub mod config;
pub mod onchain;
pub mod protocol;
pub mod server;
pub mod sessions;
pub mod upstream;

pub use config::{ProviderModelRoute, ProviderNodeConfig, UpstreamConfig};
pub use server::{start_provider_node, ProviderState, RunningProviderNode};
