use super::pool::SessionPool;
use super::types::{ExpiredSession, Session, SessionSource};
use crate::contracts::ContractClient;
use crate::error::Result;
use crate::wallet::Wallet;

impl SessionPool {
    pub async fn load_from_cache_or_contracts(
        wallet: &Wallet,
        contracts: &ContractClient,
        cache_url: &str,
    ) -> Result<Self> {
        match Self::load_from_cache_with_verification(wallet, cache_url).await {
            Ok(pool) if pool.total() > 0 => {
                tracing::info!(
                    "{} sessions loaded from cache ({} models)",
                    pool.total(),
                    pool.sessions.len()
                );
                Ok(pool)
            }
            Ok(_) | Err(_) => {
                tracing::info!("Cache unavailable or empty, loading sessions from chain RPC");
                match Self::load_from_contracts(wallet, contracts).await {
                    Ok(pool) => {
                        tracing::info!(
                            "{} sessions loaded from chain RPC ({} models)",
                            pool.total(),
                            pool.sessions.len()
                        );
                        Ok(pool)
                    }
                    Err(e) => {
                        tracing::warn!("Chain RPC session load failed: {}", e);
                        Ok(SessionPool::new())
                    }
                }
            }
        }
    }

    async fn load_from_cache_with_verification(wallet: &Wallet, cache_url: &str) -> Result<Self> {
        let url = format!("{}/mor/v1/sessions/{}", cache_url, wallet.address());
        tracing::info!("Loading sessions from cache: {}", url);

        let client = &reqwest::Client::new();

        let response = client.get(&url).send().await.map_err(|e| {
            crate::error::Error::sdk("session", format!("Cache fetch failed: {}", e))
        })?;

        let status = response.status().as_u16();
        if status == 401 || status == 403 || status == 426 {
            let body = response.text().await.unwrap_or_default();
            let error_code = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                .unwrap_or_default();

            tracing::warn!(
                "chain auth error: HTTP {} code={:?} body={}",
                status,
                error_code,
                &body[..body.len().min(200)]
            );
            let message = match error_code.as_str() {
                "attestation_required" => {
                    "DRM3 Auth attestation required. Restart the SDK to register your signing key.".to_string()
                }
                "update_required" | "version_blocked" => {
                    "SDK version is too old. Rebuild from source (cargo build --release) or update to the latest release-channel binary.".to_string()
                }
                "consumer_pass_required" => {
                    "Could not open a session. Check that your wallet holds enough MOR on Base.".to_string()
                }
                _ => format!(
                    "chain auth failed (HTTP {}). Rebuild from source or update to the latest release-channel binary.",
                    status
                ),
            };
            return Err(crate::error::Error::sdk("session", message));
        }
        if !response.status().is_success() {
            return Err(crate::error::Error::sdk(
                "session",
                format!("Cache returned status: {}", response.status()),
            ));
        }

        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct CacheSession {
            id: String,
            provider: String,
            model_id: String,
            bid_id: String,
            #[serde(default)]
            opened_at: u64,
            ends_at: u64,
            closed_at: u64,
            stake: String,
            #[serde(rename = "isActive")]
            _is_active: bool,
        }

        #[derive(serde::Deserialize)]
        struct CacheResponse {
            sessions: Vec<CacheSession>,
            active: usize,
            #[serde(default)]
            total: usize,
            #[serde(default)]
            warning: Option<String>,
            #[serde(default)]
            error: Option<String>,
        }

        let raw_json: serde_json::Value = response.json().await.map_err(|e| {
            crate::error::Error::sdk("session", format!("Cache parse failed: {}", e))
        })?;

        super::load_provenance::verify_session_provenance(&raw_json);

        let cache_data: CacheResponse = serde_json::from_value(raw_json).map_err(|e| {
            crate::error::Error::sdk("session", format!("Cache parse failed: {}", e))
        })?;

        tracing::info!(
            "Cache returned {} sessions ({} active, total: {})",
            cache_data.sessions.len(),
            cache_data.active,
            cache_data.total
        );

        if let Some(error) = cache_data.error {
            return Err(crate::error::Error::sdk(
                "session",
                format!("Cache returned error: {}", error),
            ));
        }

        if cache_data.warning.is_some() && cache_data.sessions.is_empty() {
            tracing::warn!(
                "Cache returned warning: {:?}, falling back to contracts",
                cache_data.warning
            );
            return Err(crate::error::Error::sdk(
                "session",
                "Cache returned warning, verifying with contracts".to_string(),
            ));
        }

        let mut pool = Self::new();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let mut active_count = 0;
        let mut closed_count = 0;
        let mut expired_count = 0;
        let mut skipped_blacklist = 0;
        for s in cache_data.sessions {
            if s.closed_at != 0 {
                closed_count += 1;
                tracing::debug!(
                    "Session {}…: CLOSED (closed_at={})",
                    &s.id[..16.min(s.id.len())],
                    s.closed_at
                );
                continue;
            }

            if s.ends_at > now {
                active_count += 1;
                tracing::debug!(
                    "Session {}…: ACTIVE model={} provider={}… expires_in={}m",
                    &s.id[..16.min(s.id.len())],
                    &s.model_id[..18.min(s.model_id.len())],
                    &s.provider[..12.min(s.provider.len())],
                    (s.ends_at - now) / 60
                );
                let session = Session {
                    id: s.id.clone(),
                    provider: s.provider.clone(),
                    model_id: s.model_id.to_lowercase(),
                    bid_id: s.bid_id.clone(),
                    opened_at: s.opened_at,
                    expires_at: s.ends_at,
                    stake_amount: s.stake.clone(),
                    price_per_second: "0".to_string(),
                    in_use: false,
                    source: SessionSource::Cached,
                    provider_endpoint: String::new(),
                };
                pool.add_session(session);
            } else {
                expired_count += 1;
                if pool.closed_blacklist().contains(&s.id) {
                    skipped_blacklist += 1;
                    continue;
                }
                let stake_wei: u128 = s.stake.parse().unwrap_or(0);
                let stake_mor = stake_wei as f64 / 1e18;
                let expired_ago = now - s.ends_at;
                let hours_ago = expired_ago / 3600;
                pool.expired.push(ExpiredSession {
                    id: s.id.clone(),
                    model_id: s.model_id.clone(),
                    provider: s.provider.clone(),
                    stake_mor,
                    expired_hours_ago: hours_ago,
                });
                pool.expired_stake += stake_mor;
            }
        }

        tracing::info!(
            "Session breakdown: {} active, {} expired, {} closed (skipped), {} blacklisted",
            active_count,
            expired_count,
            closed_count,
            skipped_blacklist
        );

        if cache_data.active > active_count + 2 {
            tracing::warn!(
                "Session count mismatch: cache reported {} active but we loaded {}. chain active count may include sessions that expired since last sync.",
                cache_data.active,
                active_count
            );
        }

        if !pool.expired.is_empty() {
            tracing::info!(
                "Found {} expired sessions ({:.4} MOR in expired stakes) from cache",
                pool.expired.len(),
                pool.expired_stake
            );
        }

        Ok(pool)
    }
}
