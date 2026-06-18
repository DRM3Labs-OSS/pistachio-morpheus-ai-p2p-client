use crate::error::{Error, Result};
use crate::rpc_log;
use alloy::primitives::{Address, Bytes, U256};
use alloy::providers::{Provider, ProviderBuilder};
use alloy::rpc::types::TransactionRequest;
use std::str::FromStr;
use std::time::Instant;

use super::abi::*;

mod sessions;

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
    pub(crate) provider:
        alloy::providers::RootProvider<alloy::transports::http::Http<reqwest::Client>>,
    pub(crate) diamond_address: Address,
    pub(crate) mor_token_address: Address,
    pub(crate) rpc_url: String,
}

impl ContractClient {
    pub async fn new(rpc_url: &str) -> Result<Self> {
        let provider = ProviderBuilder::new().on_http(
            rpc_url
                .parse()
                .map_err(|e| Error::config(format!("Invalid RPC URL: {}", e)))?,
        );

        let diamond_address = Address::from_str(super::DIAMOND_ADDRESS)
            .map_err(|e| Error::config(format!("Invalid diamond address: {}", e)))?;

        let mor_token_address = Address::from_str(super::MOR_TOKEN_ADDRESS)
            .map_err(|e| Error::config(format!("Invalid MOR token address: {}", e)))?;

        Ok(Self {
            provider,
            diamond_address,
            mor_token_address,
            rpc_url: rpc_url.to_string(),
        })
    }

    pub(crate) async fn call_with_fallback(
        &self,
        tx: &TransactionRequest,
        label: &str,
    ) -> Result<Bytes> {
        let req_bytes = tx.input.input.as_ref().map_or(0, |i| i.len());

        let start = Instant::now();
        let mut last_error = match self.provider.call(tx).await {
            Ok(data) => {
                rpc_log::record(rpc_log::RpcCallEntry {
                    ts: rpc_log::now_ms(),
                    method: label.to_string(),
                    rpc_method: "eth_call".to_string(),
                    endpoint: self.rpc_url.clone(),
                    latency_ms: start.elapsed().as_millis() as u64,
                    request_bytes: req_bytes,
                    response_bytes: data.len(),
                    ok: true,
                    error: None,
                });
                return Ok(data);
            }
            Err(e) => {
                let err = e.to_string();
                rpc_log::record(rpc_log::RpcCallEntry {
                    ts: rpc_log::now_ms(),
                    method: label.to_string(),
                    rpc_method: "eth_call".to_string(),
                    endpoint: self.rpc_url.clone(),
                    latency_ms: start.elapsed().as_millis() as u64,
                    request_bytes: req_bytes,
                    response_bytes: 0,
                    ok: false,
                    error: Some(err.clone()),
                });
                tracing::debug!(
                    "Primary RPC failed for {} ({}); trying fallback Base RPCs",
                    label,
                    err
                );
                err
            }
        };

        for rpc in FALLBACK_RPCS {
            let provider = match rpc.parse() {
                Ok(url) => ProviderBuilder::new().on_http(url),
                Err(e) => {
                    last_error = e.to_string();
                    continue;
                }
            };

            let fb_start = Instant::now();
            match provider.call(tx).await {
                Ok(data) => {
                    rpc_log::record(rpc_log::RpcCallEntry {
                        ts: rpc_log::now_ms(),
                        method: label.to_string(),
                        rpc_method: "eth_call".to_string(),
                        endpoint: (*rpc).to_string(),
                        latency_ms: fb_start.elapsed().as_millis() as u64,
                        request_bytes: req_bytes,
                        response_bytes: data.len(),
                        ok: true,
                        error: None,
                    });
                    return Ok(data);
                }
                Err(e) => {
                    let err = e.to_string();
                    rpc_log::record(rpc_log::RpcCallEntry {
                        ts: rpc_log::now_ms(),
                        method: label.to_string(),
                        rpc_method: "eth_call".to_string(),
                        endpoint: (*rpc).to_string(),
                        latency_ms: fb_start.elapsed().as_millis() as u64,
                        request_bytes: req_bytes,
                        response_bytes: 0,
                        ok: false,
                        error: Some(err.clone()),
                    });
                    tracing::debug!("Fallback RPC {} failed for {}: {}", rpc, label, err);
                    last_error = err;
                }
            }
        }

        Err(Error::sdk(
            "contract_call",
            format!(
                "Failed {} on every configured Base RPC: {}",
                label, last_error
            ),
        ))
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
        let provider = ProviderBuilder::new().on_http(
            rpc_url
                .parse()
                .map_err(|e| Error::config(format!("Invalid RPC URL: {}", e)))?,
        );

        let diamond = Address::from_str(diamond_address)
            .map_err(|e| Error::config(format!("Invalid diamond address: {}", e)))?;

        let mor_token = Address::from_str(mor_token_address)
            .map_err(|e| Error::config(format!("Invalid MOR token address: {}", e)))?;

        Ok(Self {
            provider,
            diamond_address: diamond,
            mor_token_address: mor_token,
            rpc_url: rpc_url.to_string(),
        })
    }
}
