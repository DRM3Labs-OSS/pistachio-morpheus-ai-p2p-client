//! HTTP fetches of wallet balance + stake from a chain-cache service.

use super::WalletBalance;

pub async fn balance_from_chain(
    cache_url: &str,
    address: &str,
) -> std::result::Result<WalletBalance, String> {
    let url = format!("{}/mor/v1/wallet/{}", cache_url, address);
    let client = &reqwest::Client::new();

    let start = std::time::Instant::now();
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("chain request failed for {}: {}", url, e))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(format!("chain returned {} for {}: {}", status, url, body));
    }

    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("chain response parse failed for {}: {}", url, e))?;

    let latency_ms = start.elapsed().as_millis();

    if let Some(version) = json.get("chainVersion").and_then(|v| v.as_str()) {
        if version < "1.6.0" {
            return Err(format!("chain version {} too old (need >=1.6.0)", version));
        }
    }

    let balances = json
        .get("balances")
        .ok_or("Missing balances in chain response")?;

    let mor_formatted = if let Some(wei_val) = balances.get("morBalanceWei") {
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

    let eth_formatted = if let Some(wei_val) = balances.get("ethBalanceWei") {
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

    tracing::info!(
        source = "chain",
        latency_ms = latency_ms,
        mor = %mor_formatted,
        eth = %eth_formatted,
        "Wallet balance from chain"
    );

    Ok(WalletBalance {
        address: address.to_string(),
        eth: eth_formatted,
        mor: mor_formatted,
        mor_allowance: "0".to_string(),
        mor_staked: "0".to_string(),
    })
}

pub struct ChainStakeData {
    pub active_mor: f64,
    pub claimable_mor: f64,
    pub active_sessions: u64,
    pub claimable_sessions: u64,
}

pub async fn stake_from_chain(
    cache_url: &str,
    address: &str,
) -> std::result::Result<ChainStakeData, String> {
    let url = format!("{}/mor/v1/wallet/{}", cache_url, address);
    let client = &reqwest::Client::new();

    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("chain stake request failed: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("chain returned {}", response.status()));
    }

    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("chain stake parse failed: {}", e))?;

    let stake = json.get("stake").unwrap_or(&serde_json::Value::Null);
    let counts = json.get("counts").unwrap_or(&serde_json::Value::Null);

    let active_mor = stake
        .get("active")
        .and_then(|v| v.as_str())
        .unwrap_or("0")
        .parse::<f64>()
        .unwrap_or(0.0);
    let claimable_mor = stake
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

    Ok(ChainStakeData {
        active_mor,
        claimable_mor,
        active_sessions,
        claimable_sessions,
    })
}
