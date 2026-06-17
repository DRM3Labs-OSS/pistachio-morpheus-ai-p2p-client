use crate::cli::OutputFormat;
use rusty_mor_staked_inference_sdk::{hex_to_bytes32, MorpheusClient, SigningContractClient};

pub(super) async fn open_session(
    client: &MorpheusClient,
    output: OutputFormat,
    model: String,
    stake: String,
) -> anyhow::Result<()> {
    use rusty_mor_staked_inference_sdk::MorRpc;

    let signing_client = SigningContractClient::new(
        &rusty_mor_staked_inference_sdk::rpc::next_write_rpc(),
        client.config.private_key.as_deref().unwrap_or(""),
        &client.config.diamond_address,
        &client.config.mor_token_address,
    )
    .await?;

    let stake_mor: f64 = stake
        .parse()
        .map_err(|_| anyhow::anyhow!("Invalid stake amount: {}", stake))?;
    let stake_wei = alloy::primitives::U256::from((stake_mor * 1e18) as u128);

    println!("Opening session for model: {}", model);
    println!("Stake amount: {} MOR", stake_mor);
    println!("Wallet: {:?}", signing_client.wallet_address());

    let balance = signing_client.get_mor_balance().await?;
    let balance_mor = balance.to::<u128>() as f64 / 1e18;
    println!("MOR balance: {:.4}", balance_mor);

    if balance < stake_wei {
        return Err(anyhow::anyhow!(
            "Insufficient MOR balance. Have {:.4}, need {} MOR",
            balance_mor,
            stake_mor
        ));
    }

    println!("Finding provider with bid for '{}' (from cache)...", model);
    let all_bids = client.find_all_bids_from_cache(&model).await;
    if all_bids.is_empty() {
        return Err(anyhow::anyhow!(
            "No provider found with bid for model '{}'. Cache may be stale - try refreshing.",
            model
        ));
    }

    println!(
        "Found {} bids in cache — trusting chain (syncs every 5s)",
        all_bids.len()
    );

    let (provider_address_str, bid_id_str, endpoint, actual_model_name, _model_id_str, _price) =
        all_bids
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("No active bids for '{}' in cache.", model))?;

    let provider_address =
        alloy::primitives::Address::parse_checksummed(&provider_address_str, None)
            .or_else(|_| provider_address_str.parse::<alloy::primitives::Address>())
            .map_err(|e| anyhow::anyhow!("Invalid provider address: {}", e))?;
    let bid_id = hex_to_bytes32(&bid_id_str)?;

    println!(
        "Found provider {:?} with bid for '{}' at {}",
        provider_address, actual_model_name, endpoint
    );

    let allowance = signing_client.get_mor_allowance().await?;
    if allowance < stake_wei {
        println!("Approving MOR spending...");
        let max_approval = alloy::primitives::U256::MAX;
        let tx_hash = signing_client.approve_mor(max_approval).await?;
        println!("Approval tx: {}", tx_hash);
    } else {
        println!("MOR already approved for spending");
    }

    println!("Requesting session approval from provider...");
    let mor_rpc = MorRpc::new(client.config.private_key.as_deref().unwrap_or(""))?;
    let bid_id_hex = format!("0x{}", hex::encode(bid_id));
    let spend = stake_wei.to_string();

    let (actual_provider_addr, approval, approval_sig) = mor_rpc
        .initiate_session(&endpoint, &bid_id_hex, &spend)
        .await?;

    let actual_provider = actual_provider_addr
        .parse::<alloy::primitives::Address>()
        .map_err(|e| anyhow::anyhow!("Invalid provider address from pubKey: {}", e))?;

    if actual_provider != provider_address {
        println!(
            "WARNING: Provider that responded ({:?}) differs from expected ({:?})",
            actual_provider, provider_address
        );
        println!("Using the responding provider's address for on-chain call");
    }

    println!(
        "Got provider approval ({} bytes) from {:?}",
        approval.len(),
        actual_provider
    );

    println!("Opening session on-chain...");
    let session_id = signing_client
        .open_session_with_approval(stake_wei, approval, approval_sig)
        .await?;

    if let Err(e) = client.refresh_sessions().await {
        eprintln!("Warning: Failed to refresh sessions: {}", e);
    }

    match output {
        OutputFormat::Json => {
            println!(
                "{}",
                serde_json::json!({
                    "success": true,
                    "sessionId": session_id,
                    "model": model,
                    "stake": stake_mor,
                    "provider": actual_provider.to_string().to_lowercase()
                })
            );
        }
        OutputFormat::Text => {
            println!("Session opened successfully!");
            println!("  Session ID: {}", session_id);
            println!("  Model: {}", model);
            println!("  Stake: {} MOR", stake_mor);
            println!("  Provider: {:?}", actual_provider);
        }
    }
    Ok(())
}
