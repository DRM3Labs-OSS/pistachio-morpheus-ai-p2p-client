//! Parallel provider-report prefetch and the post-close authoritative chain
//! snapshot. Split out of `reclaim_helpers.rs` to keep that file focused on
//! candidate gathering and small utilities.

use super::reclaim_helpers::ExpiredCandidate;
use crate::MorpheusClient;

pub(crate) async fn prefetch_provider_reports(
    client: &std::sync::Arc<MorpheusClient>,
    signing_client: &std::sync::Arc<crate::contracts::SigningContractClient>,
    expired_ids: &[ExpiredCandidate],
    trace: Option<String>,
) -> std::collections::HashMap<String, Option<(Vec<u8>, Vec<u8>)>> {
    use crate::logs::{info_with_trace, LogCategory};
    use crate::operations::close::{
        request_provider_report_for_known_provider, request_provider_report_for_session,
    };

    info_with_trace(
        LogCategory::Session,
        format!(
            "Reclaim: prefetching {} provider reports in parallel",
            expired_ids.len()
        ),
        trace.clone(),
    )
    .await;
    let prefetch_futs: Vec<_> = expired_ids
        .iter()
        .map(|candidate| {
            let client = client.clone();
            let session_hex = candidate.session_id.clone();
            let provider = candidate.provider.clone();
            let provider_endpoint = candidate.provider_endpoint.clone();
            let signing_client = signing_client.clone();
            async move {
                let id_clean = session_hex.strip_prefix("0x").unwrap_or(&session_hex);
                let session_bytes: Option<[u8; 32]> = hex::decode(id_clean).ok().and_then(|b| {
                    if b.len() == 32 {
                        let mut arr = [0u8; 32];
                        arr.copy_from_slice(&b);
                        Some(arr)
                    } else {
                        None
                    }
                });

                let report = async {
                    if let Some(ref endpoint) = provider_endpoint {
                        let url = if endpoint.starts_with("http") {
                            endpoint.clone()
                        } else {
                            format!("http://{}", endpoint)
                        };
                        if let Ok(report) = client
                            .provider_client
                            .request_provider_report(&url, &session_hex)
                            .await
                        {
                            return Some(report);
                        }
                    }
                    if let Some(ref prov) = provider {
                        if let Some(report) =
                            request_provider_report_for_known_provider(&client, prov, &session_hex)
                                .await
                        {
                            return Some(report);
                        }
                    }
                    if let Some(bytes) = session_bytes {
                        return request_provider_report_for_session(
                            &client,
                            &signing_client,
                            bytes,
                            &session_hex,
                        )
                        .await;
                    }
                    None
                };
                let result = tokio::time::timeout(std::time::Duration::from_secs(15), report).await;
                (session_hex, result.ok().flatten())
            }
        })
        .collect();
    type PrefetchedReports = std::collections::HashMap<String, Option<(Vec<u8>, Vec<u8>)>>;
    let prefetched: PrefetchedReports = futures::future::join_all(prefetch_futs)
        .await
        .into_iter()
        .collect();
    info_with_trace(
        LogCategory::Session,
        format!(
            "Reclaim: {} reports fetched, {} missing",
            prefetched.values().filter(|v| v.is_some()).count(),
            prefetched.values().filter(|v| v.is_none()).count(),
        ),
        trace,
    )
    .await;
    prefetched
}

pub(crate) async fn authoritative_snapshot(
    client: &MorpheusClient,
    _wallet_addr: &str,
) -> serde_json::Value {
    let _ = client
        .chain_session_cache
        .refresh(std::time::Duration::from_secs(15))
        .await;
    let snapshot = client.chain_session_cache.snapshot().await;
    let (active, claimable) = match snapshot {
        Some(s) => (s.active.len(), s.claimable.len()),
        None => (0, 0),
    };
    serde_json::json!({
        "activeSessions": active,
        "claimableSessions": claimable,
    })
}
