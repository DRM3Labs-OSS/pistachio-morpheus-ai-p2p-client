//! Accounting view + cache-session shapes parsed from chain-cache JSON.

#[derive(Debug, Clone, serde::Serialize)]
pub struct AccountingView {
    pub wallet_mor: f64,
    pub staked_mor: f64,
    pub reclaimable_mor: f64,
    pub locked_mor: f64,
    pub total_mor: f64,
    pub partial: bool,
    pub as_of_block: u64,
    pub eth: f64,
    pub active_count: u64,
    pub expired_count: u64,
    pub closed_count: u64,
}

impl AccountingView {
    pub fn from_chain_json(json: &serde_json::Value) -> Option<Self> {
        let acct = json.get("accounting")?;
        let parse_mor = |key: &str| -> f64 {
            acct.get(key)
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.0)
        };
        let wallet_mor = parse_mor("wallet_mor");
        let staked_mor = parse_mor("staked_mor");
        let reclaimable_mor = parse_mor("reclaimable_mor");
        let locked_mor = parse_mor("locked_mor");
        let total_mor = parse_mor("total_mor");
        let partial = acct
            .get("partial")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let as_of_block = acct
            .get("as_of_block")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let eth = acct
            .get("eth_balance")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);
        let counts = acct.get("counts").unwrap_or(&serde_json::Value::Null);
        let active_count = counts
            .get("active_open")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let expired_count = counts
            .get("expired_open")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let closed_count = counts.get("closed").and_then(|v| v.as_u64()).unwrap_or(0);

        Some(Self {
            wallet_mor,
            staked_mor,
            reclaimable_mor,
            locked_mor,
            total_mor,
            partial,
            as_of_block,
            eth,
            active_count,
            expired_count,
            closed_count,
        })
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CacheSession {
    pub id: String,
    pub provider: String,
    #[serde(rename = "modelId")]
    pub model_id: String,
    #[serde(rename = "modelName", default)]
    pub model_name: String,
    #[serde(rename = "bidId", default)]
    pub bid_id: String,
    pub stake: String,
    #[serde(rename = "stakeMor", default)]
    pub stake_mor: String,
    #[serde(rename = "openedAt", default)]
    pub opened_at: u64,
    #[serde(rename = "endsAt", default)]
    pub ends_at: u64,
    #[serde(rename = "closedAt", default)]
    pub closed_at: u64,
    #[serde(rename = "isActive", default)]
    pub is_active: bool,
    #[serde(rename = "isClaimable", default)]
    pub is_claimable: bool,
}
