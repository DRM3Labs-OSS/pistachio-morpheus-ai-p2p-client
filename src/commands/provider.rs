//! CLI handlers for `pistachio provider ...` (Morpheus Provider OpenAI-proxy node).

use std::path::PathBuf;

use pistachio::contracts::{hex_to_bytes32, ContractClient};
use pistachio::morrpc::MorRpc;
use pistachio::provider_node::config::{
    ProviderModelRoute, ProviderNodeConfig, UpstreamConfig, DEFAULT_CHAIN_ID, DEFAULT_LISTEN_ADDR,
    DEFAULT_MAX_CONCURRENT, DEFAULT_TIMESTAMP_SKEW_SECS, DEFAULT_UPSTREAM_TIMEOUT_SECS,
};
use pistachio::provider_node::onchain::{
    delete_model_bid, fetch_provider_status, mor_per_day_to_wei_per_sec, mor_to_wei,
    parse_or_hash_model_id, post_model_bid, register_provider,
};
use pistachio::provider_node::server::start_provider_node;
use pistachio::provider_node::upstream::UpstreamProxy;

use crate::cli::{OutputFormat, ProviderAction};

pub async fn handle_provider(output: OutputFormat, action: ProviderAction) -> anyhow::Result<()> {
    match action {
        ProviderAction::Init { path, force } => handle_init(path, force),
        ProviderAction::Serve {
            config,
            listen,
            health_listen,
            upstream_url,
            upstream_model,
            morpheus_model,
            bid_id,
            max_concurrent,
            skip_chain_verify,
        } => {
            handle_serve(
                config,
                listen,
                health_listen,
                upstream_url,
                upstream_model,
                morpheus_model,
                bid_id,
                max_concurrent,
                skip_chain_verify,
            )
            .await
        }
        ProviderAction::Status { config, address } => handle_status(output, config, address).await,
        ProviderAction::Register {
            endpoint,
            stake,
            config,
            dry_run,
        } => handle_register(output, endpoint, stake, config, dry_run).await,
        ProviderAction::PostBid {
            model,
            price_per_day,
            config,
            dry_run,
        } => handle_post_bid(output, model, price_per_day, config, dry_run).await,
        ProviderAction::DeleteBid {
            bid_id,
            config,
            dry_run,
        } => handle_delete_bid(output, bid_id, config, dry_run).await,
    }
}

fn handle_init(path: PathBuf, force: bool) -> anyhow::Result<()> {
    if path.exists() && !force {
        anyhow::bail!(
            "{} already exists (pass --force to overwrite)",
            path.display()
        );
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(&path, ProviderNodeConfig::starter_toml())?;
    println!("Wrote starter provider config to {}", path.display());
    println!();
    println!("Next steps:");
    println!(
        "  1. Back up your provider wallet private key in your encrypted vault before funding."
    );
    println!("  2. Export PROVIDER_PRIVATE_KEY and UPSTREAM_API_KEY (or OPENAI_API_KEY).");
    println!(
        "  3. Check status:    pistachio provider status --config {}",
        path.display()
    );
    println!(
        "  4. Local dry test:  pistachio provider serve --config {} --skip-chain-verify",
        path.display()
    );
    println!(
        "  5. Register + bid:  pistachio provider register --endpoint <host:port> --stake 100"
    );
    println!("                      pistachio provider post-bid --model llama-3.3-70b --price-per-day 0.5");
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn handle_serve(
    config_path: Option<PathBuf>,
    listen_override: Option<String>,
    health_listen_override: Option<String>,
    upstream_url: Option<String>,
    upstream_model: Option<String>,
    morpheus_model: Option<String>,
    bid_id: Option<String>,
    max_concurrent: Option<usize>,
    skip_chain_verify: bool,
) -> anyhow::Result<()> {
    let mut cfg = if let Some(path) = config_path {
        ProviderNodeConfig::from_toml_file(&path)?
    } else if let Some(url) = upstream_url {
        let up_model = upstream_model.ok_or_else(|| {
            anyhow::anyhow!("--upstream-model is required when running without --config")
        })?;
        let mor_model = morpheus_model.unwrap_or_else(|| up_model.clone());
        let mut c = ProviderNodeConfig {
            listen: listen_override
                .clone()
                .unwrap_or_else(|| DEFAULT_LISTEN_ADDR.to_string()),
            health_listen: health_listen_override.clone(),
            public_endpoint: String::new(),
            private_key: None,
            chain_id: DEFAULT_CHAIN_ID,
            max_concurrent: max_concurrent.unwrap_or(DEFAULT_MAX_CONCURRENT),
            verify_on_chain: !skip_chain_verify,
            timestamp_skew_secs: DEFAULT_TIMESTAMP_SKEW_SECS,
            rpc_url: None,
            upstream: UpstreamConfig {
                base_url: url,
                api_key: None,
                extra_headers: Default::default(),
                timeout_secs: DEFAULT_UPSTREAM_TIMEOUT_SECS,
            },
            models: vec![ProviderModelRoute {
                bid_id: bid_id.unwrap_or_default(),
                morpheus_model: mor_model,
                upstream_model: up_model,
                price_mor_per_day: None,
            }],
        };
        c.resolve_env()?;
        c
    } else {
        anyhow::bail!(
            "Provide --config <provider.toml> or --upstream-url <url> --upstream-model <model>"
        );
    };

    if let Some(l) = listen_override {
        cfg.listen = l;
    }
    if let Some(h) = health_listen_override {
        cfg.health_listen = Some(h);
    }
    if let Some(mc) = max_concurrent {
        cfg.max_concurrent = mc;
    }
    if skip_chain_verify {
        cfg.verify_on_chain = false;
    }

    let running = start_provider_node(cfg.clone()).await?;

    println!("Pistachio Morpheus Provider Node running");
    println!("  Provider wallet:  {}", running.provider_address);
    println!("  MOR-RPC TCP:      {}", running.tcp_addr);
    if let Some(h) = running.health_addr {
        println!(
            "  Health HTTP:      http://{}/health  (status: http://{}/status)",
            h, h
        );
    }
    println!("  Upstream API:     {}", cfg.upstream.base_url);
    println!(
        "  On-chain verify:  {}",
        if cfg.verify_on_chain {
            "enabled (Base Diamond via free RPC pool)"
        } else {
            "DISABLED (local/dev testing mode)"
        }
    );
    println!("  Max concurrent:   {}", cfg.max_concurrent);
    println!("  Model routes ({}):", cfg.models.len());
    for m in &cfg.models {
        let bid_disp = if m.bid_id.is_empty() {
            "(wildcard)"
        } else {
            &m.bid_id
        };
        println!(
            "    - {} -> {}  [bid: {}]",
            m.morpheus_model, m.upstream_model, bid_disp
        );
    }
    println!();
    println!("Press Ctrl-C to stop.");

    let _ = tokio::signal::ctrl_c().await;
    running.shutdown().await;
    Ok(())
}

async fn handle_status(
    output: OutputFormat,
    config_path: Option<PathBuf>,
    address_override: Option<String>,
) -> anyhow::Result<()> {
    let cfg = match config_path {
        Some(ref p) => Some(ProviderNodeConfig::from_toml_file(p)?),
        None => None,
    };

    let address = if let Some(addr) = address_override {
        addr
    } else if let Some(pk) = cfg
        .as_ref()
        .and_then(|c| c.private_key.clone())
        .or_else(|| std::env::var("PROVIDER_PRIVATE_KEY").ok())
        .or_else(|| std::env::var("PRIVATE_KEY").ok())
    {
        MorRpc::new(&pk)?.address()
    } else {
        anyhow::bail!("Provide --address <0x...> or set PROVIDER_PRIVATE_KEY / --config");
    };

    let rpc_url = cfg
        .as_ref()
        .and_then(|c| c.rpc_url.clone())
        .unwrap_or_else(pistachio::rpc::preferred_rpc_url);
    let contracts = ContractClient::new(&rpc_url).await?;
    let status = fetch_provider_status(&contracts, &address).await?;

    let upstream_http_status = if let Some(ref c) = cfg {
        let proxy = UpstreamProxy::new(&c.upstream)?;
        Some(proxy.probe_health().await.map_err(|e| e.to_string()))
    } else {
        None
    };

    match output {
        OutputFormat::Json => {
            let mut val = serde_json::to_value(&status)?;
            if let Some(res) = upstream_http_status {
                val["upstream_probe"] = match res {
                    Ok(code) => serde_json::json!({ "ok": code < 500, "http_status": code }),
                    Err(e) => serde_json::json!({ "ok": false, "error": e }),
                };
            }
            println!("{}", serde_json::to_string_pretty(&val)?);
        }
        OutputFormat::Text => {
            println!("Provider Address: {}", status.address);
            println!(
                "Registered:       {}",
                if status.registered { "YES" } else { "NO" }
            );
            if status.registered {
                println!("Endpoint:         {}", status.endpoint);
                println!("Provider Stake:   {:.4} MOR", status.stake_mor);
            }
            println!(
                "Wallet Balances:  {:.6} ETH  |  {:.4} MOR",
                status.wallet_eth, status.wallet_mor
            );
            println!("Active Bids ({}):", status.active_bids.len());
            for b in &status.active_bids {
                println!(
                    "  - {} ({})  {:.4} MOR/day  [{} wei/s]",
                    b.model_name, b.bid_id, b.price_mor_per_day, b.price_per_second_wei
                );
            }
            if let Some(res) = upstream_http_status {
                match res {
                    Ok(code) => println!("Upstream Probe:   HTTP {}", code),
                    Err(e) => println!("Upstream Probe:   FAILED ({})", e),
                }
            }
        }
    }
    Ok(())
}

fn resolve_private_key_and_rpc(config_path: Option<PathBuf>) -> anyhow::Result<(String, String)> {
    let cfg = match config_path {
        Some(ref p) => Some(ProviderNodeConfig::from_toml_file(p)?),
        None => None,
    };
    let pk = cfg
        .as_ref()
        .and_then(|c| c.private_key.clone())
        .or_else(|| std::env::var("PROVIDER_PRIVATE_KEY").ok())
        .or_else(|| std::env::var("PRIVATE_KEY").ok())
        .ok_or_else(|| {
            anyhow::anyhow!("Set PROVIDER_PRIVATE_KEY (or PRIVATE_KEY) or pass --config")
        })?;
    let rpc = cfg
        .and_then(|c| c.rpc_url)
        .unwrap_or_else(pistachio::rpc::preferred_rpc_url);
    Ok((pk, rpc))
}

async fn handle_register(
    output: OutputFormat,
    endpoint: String,
    stake_mor: f64,
    config: Option<PathBuf>,
    dry_run: bool,
) -> anyhow::Result<()> {
    let (pk, rpc_url) = resolve_private_key_and_rpc(config)?;
    let addr = MorRpc::new(&pk)?.address();
    let stake_wei = mor_to_wei(stake_mor)?;

    if dry_run {
        let preview = serde_json::json!({
            "dry_run": true,
            "action": "providerRegister",
            "provider": addr,
            "endpoint": endpoint,
            "add_stake_mor": stake_mor,
            "add_stake_wei": stake_wei.to_string(),
        });
        match output {
            OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&preview)?),
            OutputFormat::Text => {
                println!("[DRY RUN] providerRegister");
                println!("  Provider: {}", addr);
                println!("  Endpoint: {}", endpoint);
                println!("  Stake:    {} MOR ({} wei)", stake_mor, stake_wei);
            }
        }
        return Ok(());
    }

    let tx_hash = register_provider(&rpc_url, &pk, &endpoint, stake_wei).await?;
    match output {
        OutputFormat::Json => println!(
            "{}",
            serde_json::json!({ "ok": true, "provider": addr, "endpoint": endpoint, "tx_hash": tx_hash })
        ),
        OutputFormat::Text => {
            println!("Registered provider {} at {}", addr, endpoint);
            println!("  TX: {}", tx_hash);
        }
    }
    Ok(())
}

async fn handle_post_bid(
    output: OutputFormat,
    model: String,
    price_per_day: f64,
    config: Option<PathBuf>,
    dry_run: bool,
) -> anyhow::Result<()> {
    let (pk, rpc_url) = resolve_private_key_and_rpc(config)?;
    let addr = MorRpc::new(&pk)?.address();
    let model_id = parse_or_hash_model_id(&model)?;
    let model_id_hex = format!("0x{}", hex::encode(model_id));
    let wei_per_sec = mor_per_day_to_wei_per_sec(price_per_day)?;

    if dry_run {
        let preview = serde_json::json!({
            "dry_run": true,
            "action": "postModelBid",
            "provider": addr,
            "model": model,
            "model_id": model_id_hex,
            "price_mor_per_day": price_per_day,
            "price_per_second_wei": wei_per_sec.to_string(),
        });
        match output {
            OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&preview)?),
            OutputFormat::Text => {
                println!("[DRY RUN] postModelBid");
                println!("  Provider: {}", addr);
                println!("  Model:    {} ({})", model, model_id_hex);
                println!(
                    "  Price:    {} MOR/day ({} wei/sec)",
                    price_per_day, wei_per_sec
                );
            }
        }
        return Ok(());
    }

    let (tx_hash, bid_id) = post_model_bid(&rpc_url, &pk, model_id, wei_per_sec).await?;
    match output {
        OutputFormat::Json => println!(
            "{}",
            serde_json::json!({
                "ok": true,
                "provider": addr,
                "model_id": model_id_hex,
                "price_per_second_wei": wei_per_sec.to_string(),
                "tx_hash": tx_hash,
                "bid_id": bid_id,
            })
        ),
        OutputFormat::Text => {
            println!("Posted bid for {} ({:.4} MOR/day)", model, price_per_day);
            println!("  TX:     {}", tx_hash);
            if let Some(bid) = bid_id {
                println!("  Bid ID: {}", bid);
            }
        }
    }
    Ok(())
}

async fn handle_delete_bid(
    output: OutputFormat,
    bid_id: String,
    config: Option<PathBuf>,
    dry_run: bool,
) -> anyhow::Result<()> {
    let (pk, rpc_url) = resolve_private_key_and_rpc(config)?;
    let bid_bytes = hex_to_bytes32(&bid_id)?;

    if dry_run {
        let preview = serde_json::json!({
            "dry_run": true,
            "action": "deleteModelBid",
            "bid_id": bid_id,
        });
        match output {
            OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&preview)?),
            OutputFormat::Text => println!("[DRY RUN] deleteModelBid {}", bid_id),
        }
        return Ok(());
    }

    let tx_hash = delete_model_bid(&rpc_url, &pk, bid_bytes).await?;
    match output {
        OutputFormat::Json => println!(
            "{}",
            serde_json::json!({ "ok": true, "bid_id": bid_id, "tx_hash": tx_hash })
        ),
        OutputFormat::Text => {
            println!("Deleted bid {}", bid_id);
            println!("  TX: {}", tx_hash);
        }
    }
    Ok(())
}
