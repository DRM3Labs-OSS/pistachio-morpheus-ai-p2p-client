# drm3-rpc-pool

Resilient Base-chain JSON-RPC failover pool.

These are **Base mainnet RPC endpoints** (llamarpc, publicnode, alchemy, infura, and so on). Morpheus runs on Base. Do not confuse this crate with the MOR RPC protocol, which is direct TCP to inference providers and has nothing to do with this library.

## What it does

- Unbounded, priority-ordered pool of JSON-RPC endpoints.
- First-success-wins dispatch: try endpoints in priority order, return as soon as one succeeds.
- Per-endpoint health state (last success, consecutive failures, last error).
- Exponential backoff on failure with a configurable cap.
- Automatic demotion + cooldown recovery when an endpoint keeps failing.
- Capability-based routing. Some endpoints do not support `eth_getLogs`. Tag each endpoint with the RPC methods you intend to send there and the pool will skip incapable endpoints for that call.
- Metrics hooks via a `Metrics` trait: request count, latency, error rate per endpoint.
- `Transport` trait so the pool can be driven by any HTTP client. A default `reqwest`-based transport is built in.

## Usage

```rust
use drm3_rpc_pool::{RpcEndpoint, RpcPool, RpcPoolConfig, RpcCapability};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = RpcPoolConfig {
        endpoints: vec![
            RpcEndpoint {
                url: "https://base.llamarpc.com".into(),
                label: Some("llamarpc".into()),
                priority: 0,
                capabilities: vec![RpcCapability::EthCall, RpcCapability::EthBlockNumber],
                max_rps: None,
            },
            RpcEndpoint {
                url: "https://mainnet.base.org".into(),
                label: Some("base-public".into()),
                priority: 1,
                capabilities: vec![RpcCapability::EthCall, RpcCapability::EthGetLogs],
                max_rps: Some(10),
            },
        ],
    };

    let pool = RpcPool::with_default_transport(config);
    let block: serde_json::Value = pool.call("eth_blockNumber", json!([])).await?;
    println!("block = {}", block);
    Ok(())
}
```

## Configuration schema

```rust
pub struct RpcPoolConfig {
    pub endpoints: Vec<RpcEndpoint>,
}

pub struct RpcEndpoint {
    pub url: String,
    pub label: Option<String>,
    pub priority: u32,
    pub capabilities: Vec<RpcCapability>,
    pub max_rps: Option<u32>,
}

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
    Subscribe,
    Other(String),
}
```

`priority` is the sort key. Lower values are tried first. Ties are broken by insertion order.

## License

MIT © DRM3 Labs Corp. Vendored into [Pistachio](../../README.md); see the
repository [`LICENSE`](../../LICENSE).
