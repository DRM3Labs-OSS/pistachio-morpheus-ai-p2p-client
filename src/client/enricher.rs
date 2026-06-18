use std::sync::Arc;

use crate::config::Config;
use crate::contracts;
use crate::marketplace;
use crate::rpc;
use crate::session::SessionManager;
use crate::wallet;

/// Create the marketplace cache, load it from chain (degrading on failure), and
/// start its background refresh.
pub(crate) async fn init_marketplace(
    config: &Config,
    contracts: &Arc<contracts::ContractClient>,
) -> Arc<marketplace::MarketplaceCache> {
    use crate::startup;
    startup::begin("marketplace");
    let t = std::time::Instant::now();
    let marketplace = Arc::new(marketplace::MarketplaceCache::new(&config.cache_url));
    if let Err(e) = marketplace.load_from_rpc(contracts).await {
        startup::fail("marketplace", e.to_string());
        startup::set_process_state(startup::ProcessState::Degraded);
    } else {
        let data = marketplace.get().await;
        startup::done(
            "marketplace",
            Some(format!(
                "{} providers, {} bids",
                data.provider_count, data.total_bids
            )),
            t.elapsed().as_millis() as u64,
        );
    }
    marketplace.start_background_refresh(config.session_refresh_interval());
    marketplace
}

/// Create the shared signing client by trying up to 3 write RPCs, health-checking
/// each via `get_mor_balance`. Returns `None` when there's no private key or all
/// RPCs fail.
pub(crate) async fn build_signing_client(
    config: &Config,
) -> Option<Arc<contracts::SigningContractClient>> {
    let pk = config.private_key.as_ref()?;
    for _ in 0..3 {
        let url = rpc::next_write_rpc();
        match contracts::SigningContractClient::new(
            &url,
            pk,
            &config.diamond_address,
            &config.mor_token_address,
        )
        .await
        {
            Ok(sc) => match sc.get_mor_balance().await {
                Ok(_) => {
                    tracing::info!(
                        "Shared signing client ready ({})",
                        &url[..url.len().min(35)]
                    );
                    return Some(Arc::new(sc));
                }
                Err(e) => {
                    tracing::warn!(
                        "RPC {} failed health check: {}, trying next",
                        &url[..url.len().min(35)],
                        e
                    );
                    rpc::mark_write_rpc_failed(&url);
                }
            },
            Err(e) => {
                tracing::warn!(
                    "Signing client failed on {}: {}",
                    &url[..url.len().min(35)],
                    e
                );
                rpc::mark_write_rpc_failed(&url);
            }
        }
    }
    tracing::warn!("Could not create shared signing client on any RPC");
    None
}

/// Build the bidirectional model name map (sessions + marketplace bids) and the
/// derived name->id lookup, then sync names into the catalog.
pub(crate) async fn build_model_maps(
    contracts: &Arc<contracts::ContractClient>,
    session_manager: &Arc<SessionManager>,
    marketplace: &Arc<marketplace::MarketplaceCache>,
    catalog: &Arc<tokio::sync::RwLock<crate::catalog::Catalog>>,
) -> (
    std::collections::HashMap<String, String>,
    std::collections::HashMap<String, String>,
) {
    let mut model_names = {
        let pool = session_manager.pool().await;
        super::build::load_model_names_from_sessions(contracts, &pool).await
    };
    {
        let data = marketplace.get().await;
        for provider in &data.providers {
            for bid in &provider.bids {
                if !bid.model_id.is_empty() && !bid.model_name.is_empty() {
                    let id_lower = bid.model_id.to_lowercase();
                    model_names
                        .entry(id_lower.clone())
                        .or_insert_with(|| bid.model_name.clone());
                    model_names
                        .entry(bid.model_name.clone())
                        .or_insert(id_lower);
                }
            }
        }
        tracing::info!(
            "Model name map: {} entries (sessions + marketplace bids)",
            model_names.len() / 2
        );
    }
    let model_ids: std::collections::HashMap<String, String> = model_names
        .iter()
        .filter(|(k, _)| !k.starts_with("0x"))
        .map(|(name, id)| (name.clone(), id.clone()))
        .collect();
    tracing::debug!(
        "Model name mappings: {} total, {} name->id lookups",
        model_names.len(),
        model_ids.len()
    );

    {
        let catalog = catalog.read().await;
        catalog.sync_stake_names(&model_names).await;
    }
    (model_names, model_ids)
}

/// Wire the chain session cache's enricher from current marketplace data:
/// builds bid name/endpoint maps + provider endpoint snapshot, installs the
/// `SessionEnricher`, invalidates the cache, and kicks an immediate refresh.
pub(crate) async fn install_session_enricher(
    chain_session_cache: &Arc<wallet::ChainSessionCache>,
    marketplace: &Arc<marketplace::MarketplaceCache>,
    model_names_arc: &Arc<tokio::sync::RwLock<std::collections::HashMap<String, String>>>,
) {
    let names = Arc::clone(model_names_arc);
    let data = marketplace.get().await;
    let mut bid_names = std::collections::HashMap::new();
    let mut bid_endpoints = std::collections::HashMap::new();
    let mut endpoint_snapshot = std::collections::HashMap::new();
    for provider in &data.providers {
        for bid in &provider.bids {
            let bid_key = bid.bid_id.to_lowercase();
            bid_names.insert(bid_key.clone(), bid.model_name.clone());
            bid_endpoints.insert(
                bid_key,
                (provider.address.clone(), provider.endpoint.clone()),
            );
        }
        if !provider.endpoint.is_empty() {
            endpoint_snapshot.insert(provider.address.to_lowercase(), provider.endpoint.clone());
        }
    }
    tracing::info!(
        "Bid maps: {} names, {} endpoints for enricher",
        bid_names.len(),
        bid_endpoints.len()
    );
    let bid_names_arc = Arc::new(tokio::sync::RwLock::new(bid_names));
    let bid_endpoints_arc = Arc::new(tokio::sync::RwLock::new(bid_endpoints));
    let endpoint_snap = Arc::new(endpoint_snapshot);
    chain_session_cache
        .set_enricher(wallet::chain_cache::SessionEnricher {
            model_names: names,
            provider_endpoints: Box::new(move |addr| {
                let key = addr.to_lowercase();
                let ep = endpoint_snap.get(&key).cloned().or_else(|| {
                    endpoint_snap
                        .iter()
                        .find(|(k, _)| key.starts_with(k.as_str()) || k.starts_with(key.as_str()))
                        .map(|(_, v)| v.clone())
                });
                match ep {
                    Some(ep) => {
                        let blocked = crate::provider::is_provider_blocked(&ep);
                        (ep, blocked)
                    }
                    None => (String::new(), true),
                }
            }),
            bid_model_names: bid_names_arc,
            bid_endpoints: bid_endpoints_arc,
        })
        .await;
    chain_session_cache.invalidate();
    let cache_for_refresh = Arc::clone(chain_session_cache);
    tokio::spawn(async move {
        cache_for_refresh
            .refresh(std::time::Duration::from_secs(90))
            .await;
    });
}
