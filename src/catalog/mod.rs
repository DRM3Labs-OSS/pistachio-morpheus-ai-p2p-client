//! Three-level model catalog with filtering.
//!
//! # Architecture Overview
//!
//! The catalog has three distinct data layers:
//!
//! ```text
//! ┌────────────────────────────────────────────────────────────┐
//! │                    EnrichedModel View                      │
//! │  (Combined view of all three levels for API consumers)     │
//! └────────────────────────────────────────────────────────────┘
//!                              ▲
//!                              │ Merged at query time
//!       ┌──────────────────────┼──────────────────────┐
//!       │                      │                      │
//! ┌─────┴─────┐         ┌──────┴──────┐       ┌──────┴──────┐
//! │  Level 1  │         │   Level 2   │       │   Level 3   │
//! │  Static   │◀────FK──│   Probed    │◀──FK──│   Wallet    │
//! │ Metadata  │         │    Data     │       │   Stakes    │
//! └───────────┘         └─────────────┘       └─────────────┘
//!       │                      │                      │
//!  JSON files              Runtime              Contracts
//!  (immutable)            (mutable)             (blockchain)
//! ```
//!
//! # Usage Patterns
//!
//! ## 1. Exact Model Request (Backward Compatible)
//!
//! ```rust,ignore
//! // Request a specific model by ID
//! let model = catalog.get("llama-3.3-70b")?;
//! ```
//!
//! ## 2. Filtered Request
//!
//! ```rust,ignore
//! // Find any large Llama model with code capability
//! let filter = ModelFilter::new()
//!     .family(ModelFamily::Llama)
//!     .size_min(ModelSize::Large)
//!     .capability(Capability::Code)
//!     .has_capacity(true);
//!
//! let model = catalog.select(&filter, SelectionStrategy::Random)?;
//! ```
//!
//! ## 3. Preview Filter Results (HEAD)
//!
//! ```rust,ignore
//! // See what would match without making a request
//! let preview = catalog.preview(&filter);
//! println!("{} models match, {} lanes available",
//!     preview.count, preview.total_lanes_available);
//! ```
//!
//! ## 4. Access Individual Layers
//!
//! ```rust,ignore
//! // Static only (documentation data)
//! let static_models = catalog.static_models();
//!
//! // Static + probed (observed data)
//! let observed = catalog.observed_models();
//!
//! // Full enriched view
//! let enriched = catalog.all_enriched();
//! ```
//!
//! # AI Agent Instructions
//!
//! ## Updating the Catalog
//!
//! 1. **Static data** - Edit JSON files in `model-catalog/catalogs/`
//! 2. **Probed data** - Call `catalog.record_success/failure()` or run probe scripts
//! 3. **Wallet data** - Call `catalog.refresh_stakes()` to fetch from router
//!
//! ## Probe Script Example
//!
//! ```bash
//! # Probe all models and update probed data
//! ./target/release/morpheus-ai probe --all
//!
//! # Probe specific model
//! ./target/release/morpheus-ai probe llama-3.3-70b
//! ```

pub mod filter;
mod layers;
mod loader;
mod query;
pub mod schema;
mod stakes;

use crate::contracts::ContractClient;
use crate::error::Result;
use schema::{EnrichedModel, ProbedModel, StaticModel, WalletStake};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

/// Catalog staleness threshold (5 minutes).
const STALE_THRESHOLD: Duration = Duration::from_secs(300);

/// Probed data staleness threshold (5 minutes).
const PROBED_STALE_MS: u64 = 300_000;

/// Three-level model catalog.
pub struct Catalog {
    /// Level 1: Static model metadata (from JSON files)
    static_models: HashMap<String, StaticModel>,

    /// Level 2: Probed/observed data (runtime)
    probed_models: RwLock<HashMap<String, ProbedModel>>,

    /// Level 3: Wallet stakes (from router)
    wallet_stakes: RwLock<HashMap<String, WalletStake>>,

    /// Last time static catalog was loaded
    last_static_load: Instant,

    /// Last time wallet stakes were refreshed
    last_stake_refresh: RwLock<Instant>,

    /// Round-robin counter for selection
    round_robin_counter: RwLock<usize>,
}

/// Catalog summary for API responses.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CatalogSummary {
    /// Total models in static catalog
    pub total_models: usize,
    /// Models with probed data
    pub probed_models: usize,
    /// Models with wallet stakes
    pub staked_models: usize,
    /// Total staked sessions
    pub total_sessions: u32,
    /// Total available lanes
    pub total_lanes: u32,
    /// Active lanes in use
    pub active_lanes: u32,
    /// Whether static catalog is stale
    pub static_stale: bool,
    /// Seconds since last static load
    pub static_age_secs: u64,
    /// Enriched model list
    pub models: Vec<EnrichedModel>,
}

/// Legacy ModelInfo for backward compatibility.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ModelInfo {
    /// Model ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Number of providers
    pub provider_count: usize,
    /// Context length
    pub context_length: u32,
    /// Streaming support
    pub supports_streaming: bool,
    /// JSON mode support
    pub supports_json_mode: bool,
}

impl From<&EnrichedModel> for ModelInfo {
    fn from(m: &EnrichedModel) -> Self {
        Self {
            id: m.id.clone(),
            name: m.display_name.clone(),
            provider_count: m.sessions.unwrap_or(1) as usize,
            context_length: m.context_length,
            supports_streaming: true,
            supports_json_mode: true,
        }
    }
}

impl Catalog {
    /// Create a new catalog, loading static data from embedded defaults.
    pub fn new() -> Self {
        let static_models = Self::load_static_defaults();

        Self {
            static_models,
            probed_models: RwLock::new(HashMap::new()),
            wallet_stakes: RwLock::new(HashMap::new()),
            last_static_load: Instant::now(),
            last_stake_refresh: RwLock::new(Instant::now()),
            round_robin_counter: RwLock::new(0),
        }
    }

    /// Create catalog and fetch wallet stakes from contracts.
    pub async fn with_contracts(contracts: &ContractClient, wallet_address: &str) -> Result<Self> {
        let catalog = Self::new();
        catalog.refresh_stakes(contracts, wallet_address).await?;
        Ok(catalog)
    }
}

impl Default for Catalog {
    fn default() -> Self {
        Self::new()
    }
}
