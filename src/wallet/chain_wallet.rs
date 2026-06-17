use super::{AccountingView, CacheSession};

#[derive(Debug, Clone)]
pub struct ChainWalletData {
    pub address: String,
    pub eth: String,
    pub mor: String,
    pub staked: String,
    pub claimable: String,
    pub staked_f: f64,
    pub claimable_f: f64,
    pub active_sessions: u64,
    pub claimable_sessions: u64,
    pub active_session_list: Vec<CacheSession>,
    pub claimable_session_list: Vec<CacheSession>,
    pub synced_block: u64,
    pub blocks_behind: u64,
    pub accounting: Option<AccountingView>,
}

pub async fn wallet_from_chain(
    cache_url: &str,
    address: &str,
) -> std::result::Result<ChainWalletData, String> {
    let url = format!("{}/mor/v1/wallet/{}", cache_url, address);
    let client = &reqwest::Client::new();

    let mut last_err = String::new();
    for attempt in 0..4 {
        if attempt > 0 {
            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        }
        let response = match client.get(&url).send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("chain wallet request failed: {}", e);
                continue;
            }
        };
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("chain returned 401 for {}: {}", url, body));
        }
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("chain returned {} for {}: {}", status, url, body));
        }

        let json: serde_json::Value = response
            .json()
            .await
            .map_err(|e| format!("chain response parse failed: {}", e))?;
        return parse_chain_wallet_json(json, address);
    }
    Err(last_err)
}

fn parse_chain_wallet_json(
    json: serde_json::Value,
    address: &str,
) -> std::result::Result<ChainWalletData, String> {
    let balances = json.get("balances").ok_or("Missing balances")?;

    let mor = if let Some(wei_val) = balances.get("morBalanceWei") {
        let wei_str = wei_val
            .as_str()
            .map(|s| s.to_string())
            .or_else(|| wei_val.as_u64().map(|n| n.to_string()))
            .unwrap_or_else(|| wei_val.to_string().trim_matches('"').to_string());
        let wei: u128 = wei_str.parse().unwrap_or(0);
        format!("{:.4}", wei as f64 / 1e18)
    } else {
        balances
            .get("morBalance")
            .and_then(|v| v.as_str())
            .unwrap_or("0")
            .to_string()
    };

    let eth = if let Some(wei_val) = balances.get("ethBalanceWei") {
        let wei_str = wei_val
            .as_str()
            .map(|s| s.to_string())
            .or_else(|| wei_val.as_u64().map(|n| n.to_string()))
            .unwrap_or_else(|| wei_val.to_string().trim_matches('"').to_string());
        let wei: u128 = wei_str.parse().unwrap_or(0);
        format!("{:.6}", wei as f64 / 1e18)
    } else {
        balances
            .get("ethBalance")
            .and_then(|v| v.as_str())
            .unwrap_or("0")
            .to_string()
    };

    let stake = json.get("stake").unwrap_or(&serde_json::Value::Null);
    let counts = json.get("counts").unwrap_or(&serde_json::Value::Null);

    let staked_f = stake
        .get("active")
        .and_then(|v| v.as_str())
        .unwrap_or("0")
        .parse::<f64>()
        .unwrap_or(0.0);
    let claimable_f = stake
        .get("claimable")
        .and_then(|v| v.as_str())
        .unwrap_or("0")
        .parse::<f64>()
        .unwrap_or(0.0);
    let active_sessions = counts.get("active").and_then(|v| v.as_u64()).unwrap_or(0);
    let claimable_sessions = counts
        .get("claimable")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let active_session_list: Vec<CacheSession> = json
        .get("activeSessions")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let claimable_session_list: Vec<CacheSession> = json
        .get("claimableSessions")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let synced_block = json
        .get("syncedBlock")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let blocks_behind = json
        .get("blocksBehind")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    tracing::info!(
        mor = %mor, eth = %eth,
        staked = staked_f, claimable = claimable_f,
        active = active_sessions, expired = claimable_sessions,
        "Wallet data from chain (atomic)"
    );

    Ok(ChainWalletData {
        address: address.to_string(),
        eth,
        mor,
        staked: format!("{:.4}", staked_f),
        claimable: format!("{:.4}", claimable_f),
        staked_f,
        claimable_f,
        active_sessions,
        claimable_sessions,
        active_session_list,
        claimable_session_list,
        synced_block,
        blocks_behind,
        accounting: AccountingView::from_chain_json(&json),
    })
}

pub async fn fetch_wallet_full(cache_url: &str, address: &str) -> Option<ChainWalletData> {
    if cache_url.is_empty() {
        return None;
    }
    match wallet_from_chain(cache_url, address).await {
        Ok(d) => Some(d),
        Err(e) => {
            tracing::warn!(error = %e, "Wallet sync failed (RPC temporarily unavailable)");
            None
        }
    }
}

pub struct WalletCache {
    data: tokio::sync::RwLock<Option<ChainWalletData>>,
}

impl Default for WalletCache {
    fn default() -> Self {
        Self::new()
    }
}

impl WalletCache {
    pub fn new() -> Self {
        Self {
            data: tokio::sync::RwLock::new(None),
        }
    }

    pub async fn get(&self) -> Option<ChainWalletData> {
        self.data.read().await.clone()
    }

    pub async fn refresh(&self, cache_url: &str, address: &str) {
        if let Some(d) = fetch_wallet_full(cache_url, address).await {
            *self.data.write().await = Some(d);
        }
    }

    pub fn start_background_refresh(
        self: &std::sync::Arc<Self>,
        cache_url: String,
        address: String,
        interval: std::time::Duration,
    ) {
        let cache = std::sync::Arc::clone(self);
        tokio::spawn(async move {
            loop {
                cache.refresh(&cache_url, &address).await;
                tokio::time::sleep(interval).await;
            }
        });
    }
}
