// Allow large error types - our Error struct has rich attribution info
#![allow(clippy::result_large_err)]

//! # Pistachio
//!
//! Rust SDK for MOR staked AI inference. Direct to contracts, no proxy.
//!
//! ## Platforms
//!
//! - **Native CLI**: Full-featured command-line interface (`pistachio`)
//! - **Native Library**: Rust library with C FFI bindings (cdylib + staticlib)
//! - **Python**: Via FFI (PyO3 wrapper coming)
//! - **TypeScript/Node**: Via FFI (napi-rs wrapper coming)
//!
//! ## Features
//!
//! - **Direct Contracts**: SessionRouter, ProviderRegistry, Marketplace on Base
//! - **MOR RPC Protocol**: Native provider communication with ECIES encryption
//! - **Lane Concurrency**: 1 stake = 1 session = 1 concurrent lane
//! - **Session Pooling**: Efficient session management via contracts
//! - **OpenAI Compatible**: Drop-in chat completion API
//!
//! ## Quick Start
//!
//! ```rust,ignore
//! use pistachio::{MorpheusClient, ChatRequest, Message};
//!
//! #[tokio::main]
//! async fn main() -> anyhow::Result<()> {
//!     let client = MorpheusClient::from_env().await?;
//!
//!     let response = client.chat(ChatRequest {
//!         model: "llama-3.3-70b".into(),
//!         messages: vec![Message::user("Hello!")],
//!         ..Default::default()
//!     }).await?;
//!
//!     println!("{}", response.choices[0].message.content);
//!     Ok(())
//! }
//! ```

#[cfg(feature = "server")]
pub mod access;
pub mod alerts;
pub mod anthropic;
pub mod bindings;
pub mod catalog;
#[cfg(feature = "serve")]
pub mod chain_writes;
pub mod config;
pub mod contracts;
pub mod csrf_token;
#[cfg(feature = "serve")]
pub mod error;
pub mod inference;
#[cfg(feature = "serve")]
pub mod keystore;
pub mod lane;
pub mod logs;
pub mod marketplace;
pub mod model;
#[cfg(feature = "serve")]
pub mod model_health_store;
pub mod morrpc;
#[cfg(feature = "serve")]
pub mod operations;
pub mod plan;
pub mod provider;
#[cfg(feature = "serve")]
pub mod provider_node;
pub mod provider_reputation;
#[cfg(feature = "serve")]
pub mod receipt_store;
#[cfg(feature = "serve")]
pub mod reconciler;
#[cfg(feature = "serve")]
pub mod routes;
pub mod rpc;
pub mod rpc_log;
#[cfg(feature = "serve")]
pub mod rpc_store;
#[cfg(feature = "serve")]
pub mod serve;
pub mod session;
pub mod session_meta_store;
#[cfg(feature = "serve")]
pub mod ssr;
pub mod startup;
pub mod store_base;
pub mod tcp_log;
pub mod telemetry_store;
#[cfg(feature = "serve")]
pub mod template_store;
pub mod wallet;
#[cfg(feature = "serve")]
pub mod wallet_keychain;

// Re-exports for convenience
pub use catalog::filter::{FilterPreview, ModelFilter, SelectionStrategy};
pub use catalog::schema::{
    Capability, ContextTier, EnrichedModel, HealthStatus, ModelFamily, ModelMode, ModelSize,
    ProbedModel, SpeedTier, StaticModel, WalletStake,
};
pub use catalog::{Catalog, CatalogSummary, ModelInfo};
pub use config::Config;
pub use contracts::{hex_to_bytes32, model_name_to_id, ContractClient, SigningContractClient};
pub use error::{Error, ErrorSource, Result};
pub use inference::{ChatChunk, ChatRequest, ChatResponse, Message, MessageRole};
pub use lane::LaneManager;
pub use marketplace::CacheStatus;
pub use morrpc::MorRpc;
pub use session::{
    BackgroundRefreshHandle, SessionManager, SessionManagerStats, SessionPool, SessionSource,
};
pub use wallet::Wallet;

pub mod client;
pub use client::{ModelDisplay, MorpheusClient};

/// Initialize tracing/logging with WebSocket bridge.
///
/// This sets up tracing to:
/// 1. Output to stderr (default tracing_subscriber fmt layer)
/// 2. Forward all events to the WebSocket LogBroadcaster for real-time UI streaming
#[cfg(feature = "serve")]
pub fn init_tracing() {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

    // Initialize the runtime handle for async log forwarding
    logs::init_bridge_runtime();

    let _ = tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer())
        .with(logs::WebSocketBridgeLayer) // Bridge to WebSocket broadcaster
        .try_init();
}

/// Version information
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NAME: &str = "pistachio";
