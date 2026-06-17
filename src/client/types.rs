use std::sync::Arc;
use tokio::sync::RwLock;

use crate::catalog::Catalog;
use crate::config::Config;
use crate::contracts;
use crate::lane::LaneManager;
use crate::marketplace;
#[cfg(feature = "serve")]
use crate::model_health_store;
use crate::provider;
use crate::session::{self, BackgroundRefreshHandle, InFlightTracker, SessionManager};
use crate::telemetry_store;
use crate::wallet;

#[derive(Clone)]
pub struct MorpheusClient {
    pub config: Arc<Config>,
    pub wallet: Arc<wallet::Wallet>,
    pub session_manager: Arc<SessionManager>,
    pub lanes: Arc<LaneManager>,
    pub catalog: Arc<RwLock<Catalog>>,
    pub contracts: Arc<contracts::ContractClient>,
    pub chain_session_cache: Arc<wallet::ChainSessionCache>,
    pub http_client: reqwest::Client,
    pub model_names: Arc<tokio::sync::RwLock<std::collections::HashMap<String, String>>>,
    pub model_ids: Arc<tokio::sync::RwLock<std::collections::HashMap<String, String>>>,
    pub provider_client: Arc<provider::ProviderClient>,
    pub marketplace: Arc<marketplace::MarketplaceCache>,
    pub metrics_store: Option<Arc<session::metrics::MetricsStore>>,
    #[cfg(feature = "serve")]
    pub health_store: Option<Arc<model_health_store::ModelHealthStore>>,
    pub telemetry: Option<Arc<telemetry_store::TelemetryStore>>,
    pub wallet_cache: Arc<wallet::WalletCache>,
    pub signing_client: Arc<tokio::sync::RwLock<Option<Arc<contracts::SigningContractClient>>>>,
    pub quarantined_bids:
        Arc<tokio::sync::RwLock<std::collections::HashMap<String, std::time::Instant>>>,
    #[cfg(feature = "serve")]
    pub session_meta: Option<Arc<crate::session_meta_store::SessionMetaStore>>,
    pub inflight: Arc<InFlightTracker>,
    pub chain_write_lock: Arc<tokio::sync::Mutex<()>>,
    pub(crate) _refresh_handle: Arc<Option<BackgroundRefreshHandle>>,
}

#[derive(Debug, Clone)]
pub struct ModelDisplay {
    pub display_name: String,
    pub unknown: bool,
    pub suppress_from_grouping: bool,
}
