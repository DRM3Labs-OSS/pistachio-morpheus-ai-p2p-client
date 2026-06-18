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
    let hex = resp
        .get("result")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("no result: {resp}"))?;
    u64::from_str_radix(hex.trim_start_matches("0x"), 16).map_err(|e| e.to_string())
}

pub(super) async fn eth_get_logs(
    rpc_url: &str,
    address: &str,
    from_block: u64,
    to_block: u64,
    topics: &[Option<String>],
) -> Result<Vec<EventLog>, String> {
    // Serialize topics as an array where `None` slots are JSON null (wildcard).
    let topic_vals: Vec<serde_json::Value> = topics
        .iter()
        .map(|t| match t {
            Some(s) => json!(s),
            None => json!(null),
        })
        .collect();
    let params = json!([{
        "address": address,
        "fromBlock": format!("0x{:x}", from_block),
        "toBlock": format!("0x{:x}", to_block),
        "topics": topic_vals,
    }]);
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
    let arr = resp
        .get("result")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("no result: {resp}"))?;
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
