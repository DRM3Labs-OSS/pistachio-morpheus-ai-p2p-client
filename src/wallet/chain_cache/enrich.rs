//! Enrichment + grouping helpers and the on-disk known-closed cache path.

use std::collections::HashMap;

use super::types::{ChainSession, EnrichedSession, ModelSessionGroup, SessionEnricher};

pub(super) async fn enrich(
    raw: &[ChainSession],
    enricher: &SessionEnricher,
) -> Vec<EnrichedSession> {
    let names = enricher.model_names.read().await;
    let bid_names = enricher.bid_model_names.read().await;
    let bid_eps = enricher.bid_endpoints.read().await;
    raw.iter()
        .map(|s| {
            let id_hex = format!("0x{}", hex::encode(s.id));
            let model_id_hex = format!("0x{}", hex::encode(s.model_id));
            let provider_address = s.provider.to_string().to_lowercase();
            // The chain's model_id (from getSession) is a registry index,
            // not keccak256(name). Resolve via bid_id -> marketplace lookup.
            let bid_id_hex = format!("0x{}", hex::encode(s.bid_id)).to_lowercase();
            let model_name = bid_names
                .get(&bid_id_hex)
                .or_else(|| names.get(&model_id_hex))
                .or_else(|| names.get(&model_id_hex.to_lowercase()))
                .cloned()
                .unwrap_or_else(|| model_id_hex.clone());
            // Resolve provider endpoint: try chain address first, fall back to bid lookup
            let (provider_endpoint, provider_blocked) = {
                let (ep, blocked) = (enricher.provider_endpoints)(&provider_address);
                if ep.is_empty() {
                    // Chain session provider address doesn't match marketplace.
                    // Look up via bid_id → (provider_address, endpoint).
                    if let Some((_, bid_ep)) = bid_eps.get(&bid_id_hex) {
                        let b = crate::provider::is_provider_blocked(bid_ep);
                        (bid_ep.clone(), b)
                    } else {
                        (ep, blocked)
                    }
                } else {
                    (ep, blocked)
                }
            };
            let stake_wei = s.stake.to::<u128>() as f64;
            EnrichedSession {
                id_hex,
                provider_address,
                model_id_hex,
                model_name,
                bid_id_hex: format!("0x{}", hex::encode(s.bid_id)),
                stake_mor: stake_wei / 1e18,
                price_per_second: s.price_per_second.to_string(),
                opened_at: s.opened_at.to::<u64>(),
                ends_at: s.ends_at.to::<u64>(),
                provider_endpoint,
                provider_blocked,
            }
        })
        .collect()
}

pub(super) fn group_by_model(sessions: &[EnrichedSession]) -> Vec<ModelSessionGroup> {
    let mut map: HashMap<String, Vec<&EnrichedSession>> = HashMap::new();
    for s in sessions {
        map.entry(s.model_name.clone()).or_default().push(s);
    }
    let mut groups: Vec<ModelSessionGroup> = map
        .into_iter()
        .map(|(model_name, sessions)| {
            let first = &sessions[0];
            let total_stake_mor: f64 = sessions.iter().map(|s| s.stake_mor).sum();
            ModelSessionGroup {
                model_name,
                model_id_hex: first.model_id_hex.clone(),
                lane_count: sessions.len(),
                total_stake_mor,
                provider_address: first.provider_address.clone(),
                provider_endpoint: first.provider_endpoint.clone(),
                provider_blocked: first.provider_blocked,
                sessions: sessions.into_iter().cloned().collect(),
            }
        })
        .collect();
    groups.sort_by(|a, b| b.lane_count.cmp(&a.lane_count));
    groups
}

pub(super) fn closed_cache_path() -> std::path::PathBuf {
    let dir = dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".pistachio");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("known_closed_sessions.json")
}
