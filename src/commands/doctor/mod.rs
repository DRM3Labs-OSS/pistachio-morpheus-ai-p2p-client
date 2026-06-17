mod check;
mod report;

use crate::cli::*;
use rusty_mor_staked_inference_sdk::{Config, MorpheusClient};

use check::{fail, pass, warn, Check, DIM, RESET};
use report::print_results;

pub async fn handle_doctor(output: OutputFormat) -> anyhow::Result<()> {
    let mut checks: Vec<Check> = Vec::new();

    println!();
    println!(
        "  {}pistachio doctor{} v{}",
        DIM,
        RESET,
        env!("CARGO_PKG_VERSION")
    );
    println!(
        "  {}-----------------------------------------{}",
        DIM, RESET
    );
    println!();

    // 1. Config file
    let config = match Config::from_env() {
        Ok(c) => {
            checks.push(pass("Config", format!("{}", c.config_path().display())));
            Some(c)
        }
        Err(e) => {
            checks.push(fail(
                "Config",
                format!("Failed: {e}"),
                "pistachio config set private-key",
            ));
            None
        }
    };

    // 2. Wallet
    let wallet_addr = config.as_ref().and_then(|c| c.wallet_address.clone());
    match &wallet_addr {
        Some(addr) => checks.push(pass("Wallet", addr.clone())),
        None => checks.push(fail(
            "Wallet",
            "No private key configured",
            "pistachio config set private-key",
        )),
    }

    // 3. RPC
    let has_rpc = config.as_ref().map(|c| c.has_user_rpc()).unwrap_or(false);
    if has_rpc {
        checks.push(pass("RPC", "User-configured RPC endpoint"));
    } else {
        checks.push(warn(
            "RPC",
            "Using free public RPCs (may rate-limit)",
            "pistachio config set rpc-url https://base-mainnet.g.alchemy.com/v2/YOUR_KEY",
        ));
    }

    // 4. Try connecting
    let client = if wallet_addr.is_some() {
        match MorpheusClient::from_env().await {
            Ok(c) => Some(c),
            Err(e) => {
                checks.push(fail(
                    "Connection",
                    format!("Failed: {e}"),
                    "Check RPC URL and network",
                ));
                None
            }
        }
    } else {
        None
    };

    if let Some(ref client) = client {
        // 5. ETH balance
        match client.wallet().balance(&client.http_client).await {
            Ok(balance) => {
                let eth: f64 = balance.eth.parse().unwrap_or(0.0);
                let mor: f64 = balance.mor.parse().unwrap_or(0.0);
                let staked: f64 = balance.mor_staked.parse().unwrap_or(0.0);

                if eth > 0.001 {
                    checks.push(pass("ETH gas", format!("{:.6} ETH", eth)));
                } else if eth > 0.0 {
                    checks.push(warn(
                        "ETH gas",
                        format!("{:.6} ETH (low — need ~$0.01 per session)", eth),
                        "Send ETH on Base to your wallet",
                    ));
                } else {
                    checks.push(fail(
                        "ETH gas",
                        "0 ETH — cannot open sessions",
                        "Send ETH on Base to your wallet",
                    ));
                }

                // 6. MOR balance
                if mor > 5.0 || staked > 0.0 {
                    checks.push(pass(
                        "MOR",
                        format!("{:.2} free + {:.2} staked", mor, staked),
                    ));
                } else if mor > 0.0 {
                    checks.push(warn(
                        "MOR",
                        format!("{:.2} MOR (need 5-10 to stake sessions)", mor),
                        "Get MOR on Base (Uniswap, bridge from ETH mainnet)",
                    ));
                } else {
                    checks.push(fail(
                        "MOR",
                        "0 MOR — cannot stake sessions",
                        "Get MOR on Base (Uniswap, bridge from ETH mainnet)",
                    ));
                }
            }
            Err(e) => {
                checks.push(fail(
                    "Balances",
                    format!("Failed: {e}"),
                    "Check RPC connectivity",
                ));
            }
        }

        // 9. Sessions
        let pool = client.session_manager.pool().await;
        let total: usize = pool.sessions.values().map(|v| v.len()).sum();
        let expired = pool.expired.len();
        if total > 0 {
            checks.push(pass(
                "Sessions",
                format!("{} active across {} models", total, pool.sessions.len()),
            ));
        } else if expired > 0 {
            checks.push(warn(
                "Sessions",
                format!("0 active, {} expired (reclaim pending)", expired),
                "Sessions will auto-reclaim and restake",
            ));
        } else {
            checks.push(warn(
                "Sessions",
                "No sessions — start the auto-staker or stake manually",
                "pistachio serve → Auto-Staker → pick a template",
            ));
        }

        // 10. Provider availability
        let provider_client = &client.provider_client;
        let endpoints = provider_client.snapshot_endpoints().await;
        if !endpoints.is_empty() {
            checks.push(pass(
                "Providers",
                format!("{} provider endpoints cached", endpoints.len()),
            ));
        } else {
            checks.push(warn(
                "Providers",
                "No provider endpoints cached",
                "Provider endpoints load on first refresh",
            ));
        }
    }

    // 11. Data directory
    let data_dir = dirs::home_dir()
        .map(|h| h.join(".pistachio"))
        .unwrap_or_default();
    if data_dir.exists() {
        let db = data_dir.join("pistachio.db");
        if db.exists() {
            let size = std::fs::metadata(&db).map(|m| m.len()).unwrap_or(0);
            checks.push(pass(
                "Data",
                format!(
                    "{} ({:.1} MB)",
                    data_dir.display(),
                    size as f64 / 1_048_576.0
                ),
            ));
        } else {
            checks.push(pass(
                "Data",
                format!(
                    "{} (no DB yet — created on first serve)",
                    data_dir.display()
                ),
            ));
        }
    } else {
        checks.push(warn(
            "Data",
            "~/.pistachio not found",
            "Run pistachio serve to initialize",
        ));
    }

    print_results(&checks, output)
}
