//! JSON-RPC plumbing for the reconcile task: `eth_blockNumber`, `eth_getLogs`,
//! the minimal event-log shape and the address topic padding. Split out of
//! `reconcile.rs` so that file holds the reconcile policy, not the wire calls.

use serde_json::json;

/// A minimal event log shape we extract from the eth_getLogs JSON response.
#[derive(Debug, Clone)]
pub(super) struct EventLog {
    pub(super) topics: Vec<String>,
    pub(super) transaction_hash: String,
    pub(super) block_number: u64,
}

pub(super) fn pad_address_topic(addr: &str) -> String {
    let trimmed = addr.strip_prefix("0x").unwrap_or(addr).to_lowercase();
    format!("0x{:0>64}", trimmed)
}

pub(super) async fn eth_block_number(rpc_url: &str) -> Result<u64, String> {
    let val = if !crate::rpc::is_local_rpc_url(rpc_url) {
        crate::rpc::call_shared_cached("eth_blockNumber", json!([]))
            .await
            .map_err(|e| e.to_string())?
    } else {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "eth_blockNumber",
            "params": []
        });
        let resp: serde_json::Value = reqwest::Client::new()
            .post(rpc_url)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        resp.get("result")
            .cloned()
            .ok_or_else(|| format!("no result: {resp}"))?
    };
    let hex = val
        .as_str()
        .ok_or_else(|| format!("non-string blockNumber: {val}"))?;
    u64::from_str_radix(hex.trim_start_matches("0x"), 16).map_err(|e| e.to_string())
}

/// Query `eth_getLogs` with arbitrary JSON topic slots (supports both single
/// topic strings and EVM topic0 OR-arrays like `[[topicA, topicB], userTopic]`).
/// Routes through `drm3-rpc-pool` for non-local URLs so endpoints that 429 on
/// `eth_getLogs` (such as `mainnet.base.org`) are skipped automatically.
pub(super) async fn eth_get_logs_json(
    rpc_url: &str,
    address: &str,
    from_block: u64,
    to_block: u64,
    topic_vals: Vec<serde_json::Value>,
) -> Result<Vec<EventLog>, String> {
    let params = json!([{
        "address": address,
        "fromBlock": format!("0x{:x}", from_block),
        "toBlock": format!("0x{:x}", to_block),
        "topics": topic_vals,
    }]);

    let result_val = if !crate::rpc::is_local_rpc_url(rpc_url) {
        crate::rpc::shared_pool()
            .call("eth_getLogs", params)
            .await
            .map_err(|e| e.to_string())?
    } else {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "eth_getLogs",
            "params": params,
        });
        let resp: serde_json::Value = reqwest::Client::new()
            .post(rpc_url)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        if let Some(err) = resp.get("error") {
            return Err(format!("rpc error: {err}"));
        }
        resp.get("result")
            .cloned()
            .ok_or_else(|| format!("no result: {resp}"))?
    };

    let arr = result_val
        .as_array()
        .ok_or_else(|| format!("no array result: {result_val}"))?;
    let mut out = Vec::with_capacity(arr.len());
    for entry in arr {
        let topics = entry
            .get("topics")
            .and_then(|t| t.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let tx_hash = entry
            .get("transactionHash")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let block_hex = entry
            .get("blockNumber")
            .and_then(|v| v.as_str())
            .unwrap_or("0x0");
        let block_number = u64::from_str_radix(block_hex.trim_start_matches("0x"), 16).unwrap_or(0);
        out.push(EventLog {
            topics,
            transaction_hash: tx_hash,
            block_number,
        });
    }
    Ok(out)
}

#[allow(dead_code)]
pub(super) async fn eth_get_logs(
    rpc_url: &str,
    address: &str,
    from_block: u64,
    to_block: u64,
    topics: &[Option<String>],
) -> Result<Vec<EventLog>, String> {
    let topic_vals: Vec<serde_json::Value> = topics
        .iter()
        .map(|t| match t {
            Some(s) => json!(s),
            None => json!(null),
        })
        .collect();
    eth_get_logs_json(rpc_url, address, from_block, to_block, topic_vals).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_address_topic_produces_66_chars() {
        let t = pad_address_topic("0x123abc");
        assert_eq!(t.len(), 66);
        assert!(t.starts_with("0x"));
        assert!(t.ends_with("123abc"));
    }

    #[test]
    fn pad_address_topic_lowercases_and_handles_missing_prefix() {
        let t = pad_address_topic("DeAdBeeF");
        assert_eq!(t.len(), 66);
        assert!(t.ends_with("deadbeef"));
    }
}
