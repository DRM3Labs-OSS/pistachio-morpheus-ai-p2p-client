use std::sync::Arc;
use tokio::sync::RwLock;

use crate::catalog::Catalog;
use crate::config::Config;
use crate::contracts;
use crate::error::{Error, Result};
use crate::lane::LaneManager;
use crate::provider;
use crate::session::{self, InFlightTracker, SessionManager, SessionPool};
use crate::startup;
use crate::wallet;

use super::types::MorpheusClient;

pub(crate) async fn load_model_names_from_sessions(
    contracts: &contracts::ContractClient,
    pool: &SessionPool,
) -> std::collections::HashMap<String, String> {
    let mut names = std::collections::HashMap::new();

    let unique_model_ids: std::collections::HashSet<String> = pool
        .sessions
        .keys()
        .filter(|id| id.starts_with("0x") && id.len() == 66)
        .cloned()
        .collect();

    tracing::debug!(
        "Resolving {} unique model IDs from chain",
        unique_model_ids.len()
    );

    for id_hex in &unique_model_ids {
        match contracts::hex_to_bytes32(id_hex) {
            Ok(model_id) => match contracts.get_model_name(model_id).await {
                Ok(Some(name)) if !name.is_empty() => {
                    names.insert(id_hex.clone(), name.clone());
                    names.insert(name, id_hex.clone());
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::debug!("Model {} RPC lookup failed: {}", &id_hex[..12], e);
                }
            },
            Err(e) => {
                tracing::debug!("Invalid hex ID {}: {}", &id_hex[..12], e);
            }
        }
    }

    tracing::info!("Loaded {} model name mappings from chain", names.len() / 2);
    names
}

impl MorpheusClient {
    pub async fn from_env() -> Result<Self> {
        let config = Config::from_env()?;
        Self::new(config).await
    }

    pub async fn new(config: Config) -> Result<Self> {
        let http_client = reqwest::Client::builder()
            .timeout(config.request_timeout())
            .build()
            .map_err(|e| Error::config(format!("Failed to create HTTP client: {}", e)))?;

        startup::set_process_state(startup::ProcessState::Starting);

        startup::begin("wallet");
        let t = std::time::Instant::now();
        let wallet = wallet::Wallet::new(&config)?;
        let wallet = Arc::new(wallet);
        startup::done(
            "wallet",
            Some(wallet.address()[..10].to_string()),
            t.elapsed().as_millis() as u64,
        );

        startup::begin("rpc");
        let t = std::time::Instant::now();
        let contracts = contracts::ContractClient::with_addresses(
            config.get_rpc_url(),
            &config.diamond_address,
            &config.mor_token_address,
        )
        .await?;
        let contracts = Arc::new(contracts);
        startup::done(
            "rpc",
            Some(
                config
                    .get_rpc_url()
                    .split('/')
                    .nth(2)
                    .unwrap_or("")
                    .to_string(),
            ),
            t.elapsed().as_millis() as u64,
        );

        let chain_session_cache = {
            let reader = wallet::WalletReader::new(
                Arc::clone(&contracts),
                None,
                wallet.address().to_string(),
            );
            let cache = Arc::new(wallet::ChainSessionCache::new(reader));
            cache.start_background_refresh(
                config.session_refresh_interval(),
                std::time::Duration::from_secs(60),
            );
            cache
        };

        startup::set_process_state(startup::ProcessState::LoadingChain);

        startup::begin("sessions");
        let t = std::time::Instant::now();
        let session_manager = SessionManager::load_from_contracts(&wallet, &contracts).await?;
        let session_count = session_manager.pool().await.total();
        startup::done(
            "sessions",
            Some(format!("{} sessions", session_count)),
            t.elapsed().as_millis() as u64,
        );
        let session_manager = Arc::new(session_manager);

        let lanes = {
            let pool = session_manager.pool().await;
            LaneManager::from_session_pool(&pool)
        };
        let lanes = Arc::new(lanes);

        let marketplace =
            super::enricher::init_marketplace(&config, &contracts).await;

        startup::begin("models");
        let t = std::time::Instant::now();
        let catalog = Catalog::new();
        {
            let pool = session_manager.pool().await;
            catalog.refresh_stakes_from_pool(&pool).await;
        }
        let catalog = Arc::new(RwLock::new(catalog));

        let chain_write_lock = Arc::new(tokio::sync::Mutex::new(()));
        let refresh_handle = session_manager.start_background_refresh(
            Arc::clone(&wallet),
            Arc::clone(&contracts),
            config.cache_url.clone(),
            config.session_refresh_interval(),
            config.auto_renew_threshold(),
            Some(Arc::clone(&marketplace)),
            Some(Arc::clone(&catalog)),
            Some(Arc::clone(&lanes)),
            Some(Arc::clone(&chain_write_lock)),
        );

        let (model_names, model_ids) = super::enricher::build_model_maps(
            &contracts,
            &session_manager,
            &marketplace,
            &catalog,
        )
        .await;
        startup::done(
            "models",
            Some(format!("{} mappings", model_names.len() / 2)),
            t.elapsed().as_millis() as u64,
        );

        startup::begin("providers");
        let t = std::time::Instant::now();
        let provider_client = if let Some(ref pk) = config.private_key {
            provider::ProviderClient::new(pk, &config.cache_url).await?
        } else {
            provider::ProviderClient::new_browse_mode(&config.cache_url).await?
        };
        let provider_client = Arc::new(provider_client);
        provider_client
            .refresh_from_marketplace(&marketplace.get().await)
            .await;
        provider_client.start_background_refresh(config.session_refresh_interval());
        startup::done(
            "providers",
            Some(format!(
                "{} endpoints",
                marketplace.get().await.provider_count
            )),
            t.elapsed().as_millis() as u64,
        );

        let signing_client = super::enricher::build_signing_client(&config).await;

        let model_names_arc = Arc::new(tokio::sync::RwLock::new(model_names));
        let model_ids_arc = Arc::new(tokio::sync::RwLock::new(model_ids));
        super::enricher::install_session_enricher(
            &chain_session_cache,
            &marketplace,
            &model_names_arc,
        )
        .await;

        if startup::get_process_state() != startup::ProcessState::Degraded {
            startup::set_process_state(startup::ProcessState::Ready);
        }

        Ok(Self {
            config: Arc::new(config),
            wallet,
            session_manager,
            lanes,
            catalog,
            contracts,
            chain_session_cache,
            http_client,
            model_names: model_names_arc,
            model_ids: model_ids_arc,
            provider_client,
            marketplace,
            metrics_store: Some(Arc::new(session::metrics::MetricsStore::new())),
            #[cfg(feature = "serve")]
            health_store: None,
            telemetry: None,
            wallet_cache: Arc::new(wallet::WalletCache::new()),
            signing_client: Arc::new(tokio::sync::RwLock::new(signing_client)),
            quarantined_bids: Arc::new(tokio::sync::RwLock::new(std::collections::HashMap::new())),
            #[cfg(feature = "serve")]
            session_meta: None,
            inflight: Arc::new(InFlightTracker::new()),
            chain_write_lock,
            _refresh_handle: Arc::new(Some(refresh_handle)),
        })
    }
}
