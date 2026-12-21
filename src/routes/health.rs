//! Health, status, pricing, and informational endpoints.

use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::Json;

/// GET /inference/ping — lightweight liveness check. No locks, no RPC.
/// Use this for platform health checks (Fly, k8s, ECS) to avoid deadlocks
/// when the pool write lock is held during background refresh.
pub async fn ping() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

/// GET /inference/health — canonical DRM3 health protocol
pub async fn health(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let lane_stats = client.lane_stats().await;
    let cache_status = client.marketplace.status().await;
    let is_gateway = std::env::var("GATEWAY_MODE").is_ok();
    let instance = std::env::var("GATEWAY_INSTANCE").unwrap_or_default();
    let sku = if !is_gateway {
        "pistachio-cli".to_string()
    } else if instance.is_empty() || instance == "demo" {
        "pistachio-demo".to_string()
    } else {
        format!("pistachio-{}", instance)
    };

    // Dependency checks
    let cache_stale = cache_status.cache_age_secs > 600; // >10 min = stale
    let chain_ok = cache_status.connected && !cache_stale;
    let lanes_ok = lane_stats.max > 0;

    let status = if !cache_status.connected || cache_stale {
        "degraded"
    } else {
        "ok"
    };

    let chain_verification = serde_json::json!(null);

    let process_state = crate::startup::get_process_state();

    let alerts = crate::alerts::active();

    let json = serde_json::json!({
        "status": status,
        "process_state": process_state,
        "sku": sku,
        "product": "Pistachio",
        "version": env!("CARGO_PKG_VERSION"),
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "alerts": alerts,
        "dependencies": {
            "chain": {
                "status": if chain_ok { "ok" } else { "degraded" },
                "connected": cache_status.connected,
                "stale": cache_stale,
                "ageSeconds": cache_status.cache_age_secs,
                "blocksBehind": cache_status.blocks_behind,
            },
            "lanes": {
                "status": if lanes_ok { "ok" } else { "none" },
                "total": lane_stats.max,
                "active": lane_stats.active,
            },
        },
        "contracts_honored": [
            {
                "name": "Morpheus Diamond",
                "address": &client.config.diamond_address,
                "chain": "base",
                "generation": "gen7",
                "purpose": "Session staking, provider registry, marketplace"
            },
            {
                "name": "MOR Token",
                "address": &client.config.mor_token_address,
                "chain": "base",
                "purpose": "Stake token for inference sessions"
            }
        ],
        "extended": {
            "totalSessions": lane_stats.max,
            "activeLanes": lane_stats.active,
            "cacheConnected": cache_status.connected,
            "cacheUrl": cache_status.url,
            "cacheAgeSeconds": cache_status.cache_age_secs,
            "providers": cache_status.provider_count,
            "bids": cache_status.total_bids,
            "blocksBehind": cache_status.blocks_behind,
            "chain_verification": chain_verification,
        }
    });
    Json(json)
}

pub use super::health_docs::{llms_full_txt, llms_txt};

/// GET /inference/api/sdk/status — SDK status for UI gating
pub async fn sdk_status(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let is_gateway = std::env::var("GATEWAY_MODE").is_ok();
    let has_wallet = client.config.has_wallet();
    let has_api_key = client.config.has_api_key();
    // Mode reflects operational state:
    // "full" = wallet configured (local mode) or gateway mode — ready for inference
    // "setup" = no wallet configured — needs setup
    let mode = if is_gateway || has_wallet {
        "full"
    } else {
        "setup"
    };

    // Capacity is bounded by wallet MOR.
    let pass_info = serde_json::json!(null);

    let instance = std::env::var("GATEWAY_INSTANCE").ok();

    Json(serde_json::json!({
        "mode": mode,
        "hasWallet": has_wallet || is_gateway,
        "hasApiKey": has_api_key || is_gateway,
        "isGateway": is_gateway,
        "instance": instance,
        "version": env!("CARGO_PKG_VERSION"),
        "configPath": dirs::home_dir()
            .map(|h| h.join(".pistachio").join("config.toml").display().to_string())
            .unwrap_or_default(),
        "pass": pass_info,
    }))
}

/// GET /inference/api/mor/price — MOR price from chain (cached)
pub async fn mor_price(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    use std::sync::Mutex;
    use std::sync::OnceLock;

    static PRICE_CACHE: OnceLock<Mutex<(serde_json::Value, std::time::Instant)>> = OnceLock::new();
    let cache = PRICE_CACHE.get_or_init(|| {
        Mutex::new((
            serde_json::json!({"usd": 0}),
            std::time::Instant::now() - std::time::Duration::from_secs(600),
        ))
    });

    // Return cached if fresh (< 60s — chain already caches 5 min)
    {
        let cached = cache.lock().unwrap();
        if cached.1.elapsed() < std::time::Duration::from_secs(60) {
            return Json(cached.0.clone());
        }
    }

    let cache_url = client.config.cache_url.trim();
    if cache_url.is_empty() {
        let cached = cache.lock().unwrap();
        return Json(cached.0.clone());
    }

    // Fetch from configured cache /mor/v1/price
    let price_url = format!("{}/mor/v1/price", cache_url.trim_end_matches('/'));
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_default();

    if let Ok(resp) = http.get(&price_url).send().await {
        if let Ok(data) = resp.json::<serde_json::Value>().await {
            if data.get("usd").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0 {
                let mut cached = cache.lock().unwrap();
                *cached = (data.clone(), std::time::Instant::now());
                return Json(data);
            }
        }
    }

    // Return stale cache
    let cached = cache.lock().unwrap();
    Json(cached.0.clone())
}

/// GET /admin/api/alerts — active system alerts
pub async fn get_alerts() -> Json<serde_json::Value> {
    Json(serde_json::json!(crate::alerts::active()))
}

/// GET /admin/api/providers/reputation — client-side provider reliability scores
pub async fn provider_reputation() -> Json<serde_json::Value> {
    let providers = crate::provider_reputation::list_views();
    let quarantined_count = providers.iter().filter(|p| p.quarantined).count();
    Json(serde_json::json!({
        "providers": providers,
        "total": providers.len(),
        "quarantined": quarantined_count,
    }))
}

/// GET /admin/api/cache/status — detailed cache info
pub async fn cache_status(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let status = client.marketplace.status().await;
    Json(serde_json::json!({
        "url": status.url,
        "connected": status.connected,
        "ageSeconds": status.cache_age_secs,
        "providerCount": status.provider_count,
        "totalBids": status.total_bids,
        "lastFetchMs": status.last_fetch_ms,
        "blocksBehind": status.blocks_behind,
        "error": status.error,
        "message": if status.connected {
            if status.url.trim().is_empty() {
                "Direct on-chain marketplace cache active".to_string()
            } else {
                format!("Using marketplace cache at {}", status.url)
            }
        } else {
            format!("Cache disconnected: {}", status.error.unwrap_or_default())
        }
    }))
}
