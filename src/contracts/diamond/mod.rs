use crate::error::{Error, Result};
use crate::rpc::{PoolAlloyTransport, RpcReadCache};
use crate::rpc_log;
use alloy::primitives::{Address, Bytes, U256};
use alloy::providers::ProviderBuilder;
use alloy::rpc::client::RpcClient;
use alloy::rpc::types::TransactionRequest;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Instant;

mod sessions;
pub use sessions::MULTICALL_SESSION_BATCH_SIZE;

pub(crate) const MAX_ARRAY_ITEMS: usize = 10_000;

pub(crate) fn parse_bounded_usize(data: &[u8], label: &str, max: usize) -> Result<usize> {
    let val: usize = U256::from_be_slice(data).try_into().map_err(|_| {
        Error::sdk(
            "parse_error",
            format!("{} exceeds usize: {}", label, hex::encode(data)),
        )
    })?;
    if val > max {
        return Err(Error::sdk(
            "parse_error",
            format!("{} too large: {} (max {})", label, val, max),
        ));
    }
    Ok(val)
}

pub struct ContractClient {
    pub(crate) provider: alloy::providers::RootProvider<PoolAlloyTransport>,
    pub(crate) rpc_pool: Arc<drm3_rpc_pool::RpcPool>,
    pub(crate) read_cache: Arc<RpcReadCache>,
    pub(crate) pin_pool: bool,
    pub(crate) diamond_address: Address,
    pub(crate) mor_token_address: Address,
    #[allow(dead_code)]
    pub(crate) rpc_url: String,
}

impl ContractClient {
    pub async fn new(rpc_url: &str) -> Result<Self> {
        Self::with_addresses(rpc_url, super::DIAMOND_ADDRESS, super::MOR_TOKEN_ADDRESS).await
    }

    pub(crate) fn active_pool(&self) -> Arc<drm3_rpc_pool::RpcPool> {
        if self.pin_pool {
            Arc::clone(&self.rpc_pool)
        } else {
            crate::rpc::shared_pool()
        }
    }

    /// Execute a read-only `eth_call` through `drm3-rpc-pool` + `RpcReadCache`
    /// so rate limits (`429`) and timeouts automatically back off and fail over
    /// across all configured + free Base mainnet RPC endpoints.
    pub(crate) async fn call_with_fallback(
        &self,
        tx: &TransactionRequest,
        label: &str,
    ) -> Result<Bytes> {
        let to_addr = tx
            .to
            .and_then(|k| k.to().copied())
            .ok_or_else(|| Error::sdk("contract_call", format!("Missing `to` for {}", label)))?;
        let input: &[u8] = tx.input.input.as_ref().map_or(&[], |b| b.as_ref());
        let req_bytes = input.len();
        let params = serde_json::json!([
            {
                "to": format!("{:#x}", to_addr),
                "data": format!("0x{}", hex::encode(input)),
            },
            "latest"
        ]);

        let pool = self.active_pool();
        let start = Instant::now();
        match self
            .read_cache
            .call_through(&pool, "eth_call", params)
            .await
        {
            Ok(val) => {
                let hex_str = val.as_str().ok_or_else(|| {
                    Error::sdk(
                        "contract_call",
                        format!("Unexpected non-hex eth_call response for {}", label),
                    )
                })?;
                let raw = hex::decode(hex_str.trim_start_matches("0x")).map_err(|e| {
                    Error::sdk(
                        "contract_call",
                        format!("Invalid hex in eth_call response for {}: {}", label, e),
                    )
                })?;
                rpc_log::record(rpc_log::RpcCallEntry {
                    ts: rpc_log::now_ms(),
                    method: label.to_string(),
                    rpc_method: "eth_call".to_string(),
                    endpoint: "drm3-rpc-pool".to_string(),
                    latency_ms: start.elapsed().as_millis() as u64,
                    request_bytes: req_bytes,
                    response_bytes: raw.len(),
                    ok: true,
                    error: None,
                });
                crate::alerts::clear("rpc_rate_limit");
                Ok(Bytes::from(raw))
            }
            Err(e) => {
                let err = e.to_string();
                rpc_log::record(rpc_log::RpcCallEntry {
                    ts: rpc_log::now_ms(),
                    method: label.to_string(),
                    rpc_method: "eth_call".to_string(),
                    endpoint: "drm3-rpc-pool".to_string(),
                    latency_ms: start.elapsed().as_millis() as u64,
                    request_bytes: req_bytes,
                    response_bytes: 0,
                    ok: false,
                    error: Some(err.clone()),
                });
                Err(Error::sdk(
                    "contract_call",
                    format!("Failed {} on drm3-rpc-pool: {}", label, err),
                ))
            }
        }
    }

    #[allow(dead_code)]
    pub(crate) fn log_rpc_result(
        &self,
        method: &str,
        endpoint: &str,
        start: Instant,
        req_bytes: usize,
        result: std::result::Result<usize, &str>,
    ) {
        rpc_log::record(rpc_log::RpcCallEntry {
            ts: rpc_log::now_ms(),
            method: method.to_string(),
            rpc_method: "eth_call".to_string(),
            endpoint: endpoint.to_string(),
            latency_ms: start.elapsed().as_millis() as u64,
            request_bytes: req_bytes,
            response_bytes: result.unwrap_or(0),
            ok: result.is_ok(),
            error: result.err().map(|s| s.to_string()),
        });
    }

    pub async fn with_addresses(
        rpc_url: &str,
        diamond_address: &str,
        mor_token_address: &str,
    ) -> Result<Self> {
        let _: reqwest::Url = rpc_url
            .parse()
            .map_err(|e| Error::config(format!("Invalid RPC URL: {}", e)))?;

        let is_local = crate::rpc::is_local_rpc_url(rpc_url);
        let rpc_pool = crate::rpc::pool_for_url(rpc_url);
        let pin_pool = is_local || !Arc::ptr_eq(&rpc_pool, &crate::rpc::shared_pool());
        let read_cache = if is_local {
            Arc::new(RpcReadCache::new())
        } else {
            crate::rpc::shared_read_cache()
        };
        let transport = if pin_pool {
            PoolAlloyTransport::with_pool(Arc::clone(&rpc_pool), Arc::clone(&read_cache))
        } else {
            PoolAlloyTransport::shared()
        };
        let rpc_client = RpcClient::new(transport, is_local);
        let provider = ProviderBuilder::new().on_client(rpc_client);

        let diamond = Address::from_str(diamond_address)
            .map_err(|e| Error::config(format!("Invalid diamond address: {}", e)))?;

        let mor_token = Address::from_str(mor_token_address)
            .map_err(|e| Error::config(format!("Invalid MOR token address: {}", e)))?;

        Ok(Self {
            provider,
            rpc_pool,
            read_cache,
            pin_pool,
            diamond_address: diamond,
            mor_token_address: mor_token,
            rpc_url: rpc_url.to_string(),
        })
    }
}
