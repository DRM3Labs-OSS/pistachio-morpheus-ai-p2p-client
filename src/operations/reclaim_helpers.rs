use crate::MorpheusClient;

pub(crate) const CHAIN_SETTLE_MAX_SECS: u64 = 15;
pub(crate) const RECLAIM_DEADLINE_SECS: u64 = 180;

pub(crate) struct ReclaimOutcome {
    pub closed: Vec<serde_json::Value>,
    pub failed: Vec<serde_json::Value>,
    pub locked: Vec<serde_json::Value>,
    pub stale_chain_rows: Vec<serde_json::Value>,
    pub total_reclaimed: f64,
    pub total_locked: f64,
    pub funding_pool_issue: bool,
    pub gas_exhausted: bool,
    pub deadline_hit: bool,
    total_expired_stake: f64,
}

impl ReclaimOutcome {
    pub(crate) fn empty() -> Self {
        Self {
            closed: Vec::new(),
            failed: Vec::new(),
            locked: Vec::new(),
            stale_chain_rows: Vec::new(),
            total_reclaimed: 0.0,
            total_locked: 0.0,
            funding_pool_issue: false,
            gas_exhausted: false,
            deadline_hit: false,
            total_expired_stake: 0.0,
        }
    }

    pub(crate) fn set_total_expired_stake(&mut self, total: f64) {
        self.total_expired_stake = total;
    }

    pub(crate) fn total_remaining(&self) -> f64 {
        self.total_expired_stake - self.total_reclaimed
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ExpiredCandidate {
    pub session_id: String,
    pub stake_mor: f64,
    pub provider: Option<String>,
    pub provider_endpoint: Option<String>,
    pub ends_at: u64,
    pub model_name: Option<String>,
}

pub(crate) fn short_id(hex: &str) -> &str {
    &hex[..10.min(hex.len())]
}

pub(crate) fn parse_session_bytes(hex: &str) -> Option<[u8; 32]> {
    let clean = hex.strip_prefix("0x").unwrap_or(hex);
    let bytes = hex::decode(clean).ok()?;
    if bytes.len() != 32 {
        return None;
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    Some(arr)
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) async fn gather_expired(client: &MorpheusClient) -> Vec<ExpiredCandidate> {
    let mut ids: Vec<ExpiredCandidate> = Vec::new();

    let pool = client.session_manager.pool().await;

    let mut endpoint_map: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for sessions in pool.sessions.values() {
        for s in sessions {
            if !s.provider_endpoint.is_empty() {
                endpoint_map.insert(s.id.clone(), s.provider_endpoint.clone());
            }
        }
    }

    for s in &pool.expired {
        ids.push(ExpiredCandidate {
            session_id: s.id.clone(),
            stake_mor: s.stake_mor,
            provider: non_empty_provider(&s.provider),
            provider_endpoint: endpoint_map.get(&s.id).cloned(),
            ends_at: 0,
            model_name: Some(client.resolve_model_name(&s.model_id).await),
        });
    }

    for sessions in pool.sessions.values() {
        for s in sessions {
            if s.is_expired() && !ids.iter().any(|c| c.session_id == s.id) {
                let stake = s.stake_amount.parse::<u128>().unwrap_or(0) as f64 / 1e18;
                let ep = if s.provider_endpoint.is_empty() {
                    None
                } else {
                    Some(s.provider_endpoint.clone())
                };
                ids.push(ExpiredCandidate {
                    session_id: s.id.clone(),
                    stake_mor: stake,
                    provider: non_empty_provider(&s.provider),
                    provider_endpoint: ep,
                    ends_at: s.expires_at,
                    model_name: Some(client.resolve_model_name(&s.model_id).await),
                });
            }
        }
    }
    drop(pool);

    if let Some(snapshot) = client.chain_session_cache.snapshot().await {
        for s in &snapshot.claimable {
            let sid = format!("0x{}", hex::encode(s.id));
            if !ids.iter().any(|c| c.session_id == sid) {
                let stake = s.stake.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
                ids.push(ExpiredCandidate {
                    session_id: sid,
                    stake_mor: stake,
                    provider: Some(format!("{:?}", s.provider)),
                    provider_endpoint: None,
                    ends_at: s.ends_at.to_string().parse::<u64>().unwrap_or(0),
                    model_name: None,
                });
            }
        }
    }

    #[cfg(feature = "serve")]
    if let Some(ref meta) = client.session_meta {
        for c in &mut ids {
            if c.provider_endpoint.is_none() {
                c.provider_endpoint = meta.get_provider_endpoint(&c.session_id);
            }
        }
    }

    ids
}

fn non_empty_provider(provider: &str) -> Option<String> {
    let normalized = provider.to_lowercase();
    let clean = normalized.strip_prefix("0x").unwrap_or(&normalized);
    if normalized.is_empty() || (clean.len() == 40 && clean.chars().all(|c| c == '0')) {
        None
    } else {
        Some(normalized)
    }
}

const RPC_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

pub(crate) async fn get_session_with_retries(
    client: &MorpheusClient,
    session_bytes: [u8; 32],
) -> crate::error::Result<crate::contracts::SessionInfo> {
    for attempt in 0..4 {
        let result = tokio::time::timeout(
            RPC_READ_TIMEOUT,
            client.contracts.get_session_raw(session_bytes),
        )
        .await;
        match result {
            Ok(Ok(info)) => return Ok(info),
            Ok(Err(e)) => {
                if attempt == 3 {
                    return Err(e);
                }
            }
            Err(_) => {
                if attempt == 3 {
                    return Err(crate::error::Error::sdk(
                        "rpc_timeout",
                        format!(
                            "RPC read timed out after {}s (4 attempts)",
                            RPC_READ_TIMEOUT.as_secs()
                        ),
                    ));
                }
                tracing::warn!(
                    "get_session RPC timeout (attempt {}/4), retrying",
                    attempt + 1
                );
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(
            600 * (attempt as u64 + 1),
        ))
        .await;
    }
    unreachable!("retry loop always returns")
}

pub(crate) use super::reclaim_prefetch::{authoritative_snapshot, prefetch_provider_reports};
