//! Provider resolution + report fetching for the close path. Split out of
//! `close.rs` so the close body and the provider lookup helpers live apart.

use crate::contracts::SigningContractClient;
use crate::MorpheusClient;

/// Acquires the provider-signed report for a close: prefers the endpoint stored
/// at stake time (avoids the on-chain address mismatch from issue 008), then
/// falls back to on-chain provider resolution.
pub(super) async fn fetch_close_report(
    client: &MorpheusClient,
    signing_client: &SigningContractClient,
    session_id: [u8; 32],
    session_id_full: &str,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let stored_endpoint = {
        let pool = client.session_manager.pool().await;
        let from_pool = pool
            .sessions
            .values()
            .flat_map(|v| v.iter())
            .find(|s| s.id == session_id_full)
            .and_then(|s| {
                if s.provider_endpoint.is_empty() {
                    None
                } else {
                    Some(s.provider_endpoint.clone())
                }
            });
        // Fall back to SQLite meta store (survives restarts)
        #[cfg(feature = "serve")]
        let from_pool = from_pool.or_else(|| {
            client
                .session_meta
                .as_ref()
                .and_then(|m| m.get_provider_endpoint(session_id_full))
        });
        from_pool
    };

    if let Some(ref endpoint) = stored_endpoint {
        // Use the endpoint we staked with — call provider directly, bypassing
        // the address→endpoint lookup that fails due to on-chain address mismatch.
        let url = if endpoint.starts_with("http") {
            endpoint.clone()
        } else {
            format!("http://{}", endpoint)
        };
        tracing::info!(
            "Requesting provider report via stored endpoint {} for session {}",
            &url,
            &session_id_full[..18.min(session_id_full.len())]
        );
        match tokio::time::timeout(
            std::time::Duration::from_secs(15),
            client
                .provider_client
                .request_provider_report(&url, session_id_full),
        )
        .await
        {
            Ok(Ok(report)) => {
                tracing::info!(
                    "Got provider report via stored endpoint for session {}",
                    &session_id_full[..18.min(session_id_full.len())]
                );
                Some(report)
            }
            Ok(Err(e)) => {
                tracing::warn!("Provider report failed via stored endpoint: {}", e);
                None
            }
            Err(_) => {
                tracing::warn!("Provider report timed out (stored endpoint)");
                None
            }
        }
    } else {
        // Fall back to on-chain address lookup (may fail — issue 008)
        match tokio::time::timeout(
            std::time::Duration::from_secs(15),
            request_provider_report_for_session(
                client,
                signing_client,
                session_id,
                session_id_full,
            ),
        )
        .await
        {
            Ok(report) => report,
            Err(_) => {
                tracing::warn!(
                    "Provider report timed out for session {}",
                    &session_id_full[..18.min(session_id_full.len())]
                );
                None
            }
        }
    }
}

pub(crate) async fn request_provider_report_for_session(
    client: &MorpheusClient,
    signing_client: &SigningContractClient,
    session_id: [u8; 32],
    session_id_full: &str,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let provider_addr =
        resolve_provider_for_session(client, signing_client, session_id, session_id_full).await?;
    request_provider_report_for_known_provider(client, &provider_addr, session_id_full).await
}

pub(crate) async fn request_provider_report_for_known_provider(
    client: &MorpheusClient,
    provider_addr: &str,
    session_id_full: &str,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let provider_addr = normalize_provider(Some(provider_addr.to_string()))?;
    let mut endpoint = provider_endpoint(client, &provider_addr).await;
    if endpoint.is_none() {
        client
            .provider_client
            .refresh_from_marketplace(&client.marketplace.get().await)
            .await;
        endpoint = provider_endpoint(client, &provider_addr).await;
    }
    let Some(url) = endpoint else {
        tracing::warn!(
            "No provider endpoint for session {} provider {}",
            &session_id_full[..18.min(session_id_full.len())],
            provider_addr
        );
        return None;
    };

    match client
        .provider_client
        .request_provider_report(&url, session_id_full)
        .await
    {
        Ok(report) => Some(report),
        Err(e) => {
            tracing::warn!(
                "Provider report failed for session {} provider {}: {}",
                &session_id_full[..18.min(session_id_full.len())],
                provider_addr,
                e
            );
            None
        }
    }
}

async fn provider_endpoint(client: &MorpheusClient, provider_addr: &str) -> Option<String> {
    let marketplace_data = client.marketplace.get().await;
    let from_marketplace = marketplace_data
        .providers
        .iter()
        .find(|p| p.address.eq_ignore_ascii_case(provider_addr))
        .map(|p| p.endpoint.clone());
    if from_marketplace.is_some() {
        return from_marketplace;
    }
    client.provider_client.get_endpoint(provider_addr).await
}

async fn resolve_provider_for_session(
    client: &MorpheusClient,
    _signing_client: &SigningContractClient,
    session_id: [u8; 32],
    session_id_full: &str,
) -> Option<String> {
    let session_id_lc = session_id_full.to_lowercase();

    let provider_from_pool = {
        let pool = client.session_manager.pool().await;
        pool.get_expired()
            .iter()
            .find(|e| e.id.eq_ignore_ascii_case(&session_id_lc))
            .map(|e| e.provider.clone())
            .or_else(|| {
                pool.sessions
                    .values()
                    .flatten()
                    .find(|s| s.id.eq_ignore_ascii_case(&session_id_lc))
                    .map(|s| s.provider.clone())
            })
    };
    if let Some(provider) = normalize_provider(provider_from_pool) {
        return Some(provider);
    }

    if let Some(snapshot) = client.chain_session_cache.snapshot().await {
        if let Some(session) = snapshot
            .active
            .iter()
            .chain(snapshot.claimable.iter())
            .find(|s| s.id == session_id)
        {
            let provider = session.provider.to_string().to_lowercase();
            if !is_zero_address(&provider) {
                return Some(provider);
            }
        }
    }

    match client.contracts.get_session_raw(session_id).await {
        Ok(info) => {
            let provider = info.provider.to_string().to_lowercase();
            if is_zero_address(&provider) {
                tracing::warn!(
                    "Session {} has zero provider on-chain",
                    &session_id_full[..18.min(session_id_full.len())]
                );
                None
            } else {
                Some(provider)
            }
        }
        Err(e) => {
            tracing::warn!(
                "Could not resolve provider for session {} from chain: {}",
                &session_id_full[..18.min(session_id_full.len())],
                e
            );
            None
        }
    }
}

fn normalize_provider(provider: Option<String>) -> Option<String> {
    provider
        .map(|p| p.to_lowercase())
        .filter(|p| !p.is_empty() && !is_zero_address(p))
}

fn is_zero_address(address: &str) -> bool {
    let clean = address.strip_prefix("0x").unwrap_or(address);
    clean.len() == 40 && clean.chars().all(|c| c == '0')
}
