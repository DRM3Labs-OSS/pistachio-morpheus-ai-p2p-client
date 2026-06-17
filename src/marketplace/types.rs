use serde::{Deserialize, Serialize};

pub(crate) const STIPEND_FACTOR: f64 = 0.00315;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bid {
    pub bid_id: String,
    pub model_id: String,
    pub model_name: String,
    pub price_per_second: String,
    pub price_mor_per_day: f64,
    pub price_mor_per_week: f64,
    pub days_for_10_mor: String,
    pub duration_for_100_mor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    pub address: String,
    pub endpoint: String,
    pub bids: Vec<Bid>,
    #[serde(default)]
    pub signed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStatus {
    pub url: String,
    pub connected: bool,
    pub last_fetch_ms: u64,
    pub cache_age_secs: u64,
    pub provider_count: usize,
    pub total_bids: usize,
    pub error: Option<String>,
    #[serde(default)]
    pub source: String,
    pub blocks_behind: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MarketplaceData {
    pub providers: Vec<Provider>,
    pub provider_count: usize,
    pub total_bids: usize,
    pub loaded_at: u64,
    pub cache_url: String,
    pub fetch_time_ms: u64,
    pub source: String,
    pub blocks_behind: u64,
    #[serde(default)]
    pub signed_providers: usize,
    #[serde(default)]
    pub receipt_count: usize,
    #[serde(default)]
    pub merkle_root: String,
}

pub(crate) fn format_minutes(price_per_sec: f64, mor_amount: f64) -> String {
    if price_per_sec <= 0.0 {
        return "?".to_string();
    }
    let stipend_wei = mor_amount * STIPEND_FACTOR * 1e18;
    let duration_secs = stipend_wei / price_per_sec;
    let minutes = (duration_secs / 60.0).round() as u64;
    if minutes >= 60 {
        format!("{}h {}m", minutes / 60, minutes % 60)
    } else {
        format!("{}m", minutes)
    }
}

impl MarketplaceData {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "providers": self.providers.iter().map(|p| {
                serde_json::json!({
                    "address": p.address,
                    "endpoint": p.endpoint,
                    "bidCount": p.bids.len(),
                    "signed": p.signed,
                    "bids": p.bids.iter().map(|b| {
                        serde_json::json!({
                            "bidId": b.bid_id,
                            "modelId": b.model_id,
                            "model": b.model_name,
                            "pricePerSecond": b.price_per_second,
                            "priceMorPerDay": format!("{:.6}", b.price_mor_per_day),
                            "priceMorPerWeek": format!("{:.4}", b.price_mor_per_week),
                            "daysFor10Mor": b.days_for_10_mor,
                            "durationFor100Mor": b.duration_for_100_mor,
                        })
                    }).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>(),
            "providerCount": self.provider_count,
            "totalBids": self.total_bids,
            "signedProviders": self.signed_providers,
            "receiptCount": self.receipt_count,
            "merkleRoot": self.merkle_root,
            "timestamp": self.loaded_at,
            "cacheUrl": self.cache_url,
            "fetchTimeMs": self.fetch_time_ms,
            "cacheAgeSeconds": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                .saturating_sub(self.loaded_at),
        })
    }
}
