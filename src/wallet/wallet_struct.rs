//! The local `Wallet` (key + address + direct RPC balance reads).

use crate::config::Config;
use crate::error::Result;
use sha3::Digest;

use super::WalletBalance;

pub struct Wallet {
    address: String,
    private_key: String,
    rpc_url: String,
    mor_token_address: String,
}

impl Wallet {
    pub fn new(config: &Config) -> Result<Self> {
        let (private_key, address) = if let Some(ref pk) = config.private_key {
            let key = pk.strip_prefix("0x").unwrap_or(pk).to_string();
            let addr = config.wallet_address.clone().unwrap_or_else(|| {
                if let Ok(pk_bytes) = hex::decode(&key) {
                    if let Ok(signing_key) =
                        k256::ecdsa::SigningKey::from_bytes((&pk_bytes[..]).into())
                    {
                        let pubkey = signing_key.verifying_key().to_encoded_point(false);
                        let hash = sha3::Keccak256::digest(&pubkey.as_bytes()[1..]);
                        return format!("0x{}", hex::encode(&hash[12..]));
                    }
                }
                "0x0000000000000000000000000000000000000000".to_string()
            });
            (key, addr)
        } else {
            let addr = config
                .wallet_address
                .clone()
                .unwrap_or_else(|| "0x0000000000000000000000000000000000000000".to_string());
            (String::new(), addr)
        };

        Ok(Self {
            address,
            private_key,
            rpc_url: config.get_rpc_url().to_string(),
            mor_token_address: config.mor_token_address.clone(),
        })
    }

    pub fn has_key(&self) -> bool {
        !self.private_key.is_empty()
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn address_hex(&self) -> String {
        self.address.clone()
    }

    pub fn private_key(&self) -> &str {
        &self.private_key
    }

    pub async fn balance(&self, client: &reqwest::Client) -> Result<WalletBalance> {
        let eth_balance = self
            .get_eth_balance(client)
            .await
            .unwrap_or_else(|_| "0".to_string());

        let mor_balance = self.get_mor_balance(client).await.unwrap_or_else(|e| {
            tracing::warn!("Failed to get MOR balance via RPC: {}", e);
            "unknown".to_string()
        });

        Ok(WalletBalance {
            address: self.address.clone(),
            eth: eth_balance,
            mor: mor_balance,
            mor_allowance: "0".to_string(),
            mor_staked: "0".to_string(),
        })
    }

    async fn get_eth_balance(&self, client: &reqwest::Client) -> Result<String> {
        let payload = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_getBalance",
            "params": [&self.address, "latest"],
            "id": 1
        });

        let response = client.post(&self.rpc_url).json(&payload).send().await?;
        let json: serde_json::Value = response.json().await?;

        if let Some(result) = json.get("result").and_then(|v| v.as_str()) {
            let wei =
                u128::from_str_radix(result.strip_prefix("0x").unwrap_or(result), 16).unwrap_or(0);
            let eth = wei as f64 / 1e18;
            return Ok(format!("{:.6}", eth));
        }

        Ok("0".to_string())
    }

    async fn get_mor_balance(&self, client: &reqwest::Client) -> Result<String> {
        let address_padded = format!(
            "000000000000000000000000{}",
            self.address.strip_prefix("0x").unwrap_or(&self.address)
        );
        let data = format!("0x70a08231{}", address_padded);

        let payload = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "eth_call",
            "params": [{
                "to": &self.mor_token_address,
                "data": data
            }, "latest"],
            "id": 1
        });

        let response = client.post(&self.rpc_url).json(&payload).send().await?;
        let json: serde_json::Value = response.json().await?;

        if let Some(result) = json.get("result").and_then(|v| v.as_str()) {
            let balance =
                u128::from_str_radix(result.strip_prefix("0x").unwrap_or(result), 16).unwrap_or(0);
            let mor = balance as f64 / 1e18;
            return Ok(format!("{:.4}", mor));
        }

        if let Some(error) = json.get("error") {
            tracing::warn!("RPC error fetching MOR balance: {}", error);
        }

        Ok("unknown".to_string())
    }
}
