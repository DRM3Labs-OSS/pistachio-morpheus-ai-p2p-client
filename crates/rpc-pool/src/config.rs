//! Configuration types for the RPC pool.

use serde::{Deserialize, Serialize};

use crate::error::RpcError;

/// A single JSON-RPC endpoint.
///
/// `priority` is the sort key. Lower values are tried first. Ties are broken
/// by insertion order in the `endpoints` vector.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RpcEndpoint {
    /// HTTP(S) URL for this endpoint. Env-var templating is the caller's
    /// responsibility — the pool treats this as a literal URL.
    pub url: String,

    /// Human-readable label (e.g. `"alchemy-mainnet"`, `"llamarpc"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,

    /// Sort key. Lower is tried first. Defaults to 0 on deserialize.
    #[serde(default)]
    pub priority: u32,

    /// Methods (or method families) this endpoint is known to support.
    /// Empty list = "assume it supports everything". Non-empty list = strict
    /// routing: only calls whose capability appears here will dispatch.
    #[serde(default)]
    pub capabilities: Vec<RpcCapability>,

    /// Client-side throttle hint. `None` = unthrottled. The pool currently
    /// logs this but does not enforce it; callers that want a hard throttle
    /// should layer their own governor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rps: Option<u32>,
}

impl RpcEndpoint {
    /// Construct a new endpoint with all-capable routing (empty `capabilities`).
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            label: None,
            priority: 0,
            capabilities: Vec::new(),
            max_rps: None,
        }
    }

    /// Short tag for logs and metrics — label if set, else URL.
    pub fn tag(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.url)
    }

    /// Whether this endpoint can serve a given capability.
    ///
    /// An empty capability list is treated as "supports everything" — this
    /// matches operator intuition for minimally-configured endpoints.
    pub fn supports(&self, capability: &RpcCapability) -> bool {
        if self.capabilities.is_empty() {
            return true;
        }
        self.capabilities.iter().any(|c| c == capability)
    }
}

/// Unbounded pool configuration. Order matters only insofar as `priority` ties
/// are broken by it.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RpcPoolConfig {
    pub endpoints: Vec<RpcEndpoint>,
}

impl RpcPoolConfig {
    /// Quick constructor from a list of plain URLs. All endpoints get
    /// `priority = index`, no label, no capability list.
    pub fn from_urls<I, S>(urls: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let endpoints = urls
            .into_iter()
            .enumerate()
            .map(|(i, url)| RpcEndpoint {
                url: url.into(),
                label: None,
                priority: i as u32,
                capabilities: Vec::new(),
                max_rps: None,
            })
            .collect();
        Self { endpoints }
    }

    /// Reject empty or duplicate-URL configs.
    pub fn validate(&self) -> Result<(), RpcError> {
        if self.endpoints.is_empty() {
            return Err(RpcError::Config("endpoint list is empty".into()));
        }
        let mut seen = std::collections::HashSet::new();
        for ep in &self.endpoints {
            if ep.url.trim().is_empty() {
                return Err(RpcError::Config("endpoint URL is empty".into()));
            }
            if !seen.insert(ep.url.clone()) {
                return Err(RpcError::Config(format!(
                    "duplicate endpoint URL: {}",
                    ep.url
                )));
            }
        }
        Ok(())
    }
}

/// Capabilities an endpoint may declare. Matched against method names inside
/// the pool.
///
/// Not every JSON-RPC method maps to a dedicated variant. The common methods
/// Pistachio uses are enumerated; everything else falls into `Other`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RpcCapability {
    EthCall,
    EthGetLogs,
    EthBlockNumber,
    EthChainId,
    EthGetBalance,
    EthGetTransactionReceipt,
    EthGetTransactionCount,
    EthSendRawTransaction,
    EthEstimateGas,
    EthGasPrice,
    /// WebSocket/pub-sub subscription (implementation-defined).
    Subscribe,
    /// Anything else. Match by the wire method name, e.g. `"debug_traceCall"`.
    Other(String),
}

impl RpcCapability {
    /// Derive the capability for a given JSON-RPC method name. Unknown methods
    /// become `Other(method.to_string())`.
    pub fn for_method(method: &str) -> Self {
        match method {
            "eth_call" => RpcCapability::EthCall,
            "eth_getLogs" => RpcCapability::EthGetLogs,
            "eth_blockNumber" => RpcCapability::EthBlockNumber,
            "eth_chainId" => RpcCapability::EthChainId,
            "eth_getBalance" => RpcCapability::EthGetBalance,
            "eth_getTransactionReceipt" => RpcCapability::EthGetTransactionReceipt,
            "eth_getTransactionCount" => RpcCapability::EthGetTransactionCount,
            "eth_sendRawTransaction" => RpcCapability::EthSendRawTransaction,
            "eth_estimateGas" => RpcCapability::EthEstimateGas,
            "eth_gasPrice" => RpcCapability::EthGasPrice,
            "eth_subscribe" | "eth_unsubscribe" => RpcCapability::Subscribe,
            other => RpcCapability::Other(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_capabilities_supports_anything() {
        let ep = RpcEndpoint::new("https://rpc");
        assert!(ep.supports(&RpcCapability::EthGetLogs));
        assert!(ep.supports(&RpcCapability::Other("debug_traceCall".into())));
    }

    #[test]
    fn explicit_capabilities_exclude_others() {
        let ep = RpcEndpoint {
            url: "https://rpc".into(),
            label: None,
            priority: 0,
            capabilities: vec![RpcCapability::EthCall],
            max_rps: None,
        };
        assert!(ep.supports(&RpcCapability::EthCall));
        assert!(!ep.supports(&RpcCapability::EthGetLogs));
    }

    #[test]
    fn validate_rejects_empty_pool() {
        let cfg = RpcPoolConfig::default();
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn validate_rejects_duplicate_urls() {
        let cfg = RpcPoolConfig::from_urls(["https://rpc.a", "https://rpc.a"]);
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn validate_accepts_priority_ties() {
        let cfg = RpcPoolConfig {
            endpoints: vec![
                RpcEndpoint {
                    url: "https://a".into(),
                    priority: 5,
                    ..RpcEndpoint::new("https://a")
                },
                RpcEndpoint {
                    url: "https://b".into(),
                    priority: 5,
                    ..RpcEndpoint::new("https://b")
                },
            ],
        };
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn capability_for_known_methods() {
        assert_eq!(
            RpcCapability::for_method("eth_call"),
            RpcCapability::EthCall
        );
        assert_eq!(
            RpcCapability::for_method("eth_getLogs"),
            RpcCapability::EthGetLogs
        );
        assert_eq!(
            RpcCapability::for_method("eth_subscribe"),
            RpcCapability::Subscribe
        );
    }

    #[test]
    fn capability_for_unknown_method() {
        let cap = RpcCapability::for_method("debug_traceCall");
        assert_eq!(cap, RpcCapability::Other("debug_traceCall".into()));
    }

    #[test]
    fn tag_falls_back_to_url() {
        let mut ep = RpcEndpoint::new("https://rpc");
        assert_eq!(ep.tag(), "https://rpc");
        ep.label = Some("cool".into());
        assert_eq!(ep.tag(), "cool");
    }
}
