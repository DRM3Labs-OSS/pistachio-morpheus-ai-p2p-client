use pistachio::MorpheusClient;

pub(super) async fn test_session(
    client: &MorpheusClient,
    model: String,
    stake: String,
    requested: Option<String>,
) -> anyhow::Result<()> {
    use pistachio::MorRpc;

    println!("Testing session approval flow for model: {}", model);
    println!("Loading marketplace data...");
    if let Err(e) = client.marketplace.ensure_loaded().await {
        eprintln!("Failed to load marketplace: {}", e);
        return Ok(());
    }

    let (
        provider_address_str,
        bid_id_str,
        endpoint,
        actual_model_name,
        _actual_model_id_str,
        price_per_second_u128,
    ) = match client
        .find_all_bids_from_cache(&model)
        .await
        .into_iter()
        .find(|bid| super::matches_bid(&bid.1, &requested))
    {
        Some(result) => result,
        None => {
            eprintln!("No provider found with active bid for model '{}'", model);
            eprintln!("   The cache may be stale or no providers offer this model.");
            return Ok(());
        }
    };

    println!("Found bid in cache:");
    println!("  Provider: {}", provider_address_str);
    println!("  Bid ID: {}", bid_id_str);
    println!("  Endpoint: {}", endpoint);
    println!("  Model: {}", actual_model_name);
    println!(
        "  Price: {} wei/sec ({:.6} MOR/day)",
        price_per_second_u128,
        (price_per_second_u128 as f64 * 86400.0) / 1e18
    );

    let mor_rpc = MorRpc::new(client.config.private_key.as_deref().unwrap_or(""))?;
    let test_spend = super::stake_amount(&stake)?.to_string();

    println!("\nContacting provider to get approval...");
    let result = mor_rpc
        .initiate_session(&endpoint, &bid_id_str, &test_spend)
        .await;

    match result {
        Ok((actual_provider_addr, approval_bytes, _sig_bytes)) => {
            println!("Provider returned approval!");
            println!("  Provider address (from pubkey): {}", actual_provider_addr);
            println!("  Approval length: {} bytes", approval_bytes.len());

            if approval_bytes.len() >= 128 {
                let approval_bid_id = format!("0x{}", hex::encode(&approval_bytes[0..32]));
                let chain_id_bytes = &approval_bytes[32..64];
                let chain_id =
                    u64::from_be_bytes(chain_id_bytes[24..32].try_into().unwrap_or([0u8; 8]));
                let user_in_approval = format!("0x{}", hex::encode(&approval_bytes[76..96]));

                println!("\n  Approval contents:");
                println!("    Bid ID: {}", approval_bid_id);
                println!("    Chain ID: {}", chain_id);
                println!("    User: {}", user_in_approval);

                if approval_bid_id.to_lowercase() == bid_id_str.to_lowercase() {
                    println!("\nBid ID in approval MATCHES what we sent!");
                    println!("  Session creation should work.");
                } else {
                    println!("\nBID ID MISMATCH!");
                    println!("   We sent: {}", bid_id_str);
                    println!("   Approval contains: {}", approval_bid_id);
                }

                if actual_provider_addr.to_lowercase() == provider_address_str.to_lowercase() {
                    println!("\nProvider address matches cache.");
                } else {
                    println!("\nProvider address different from cache:");
                    println!("   Cache has: {}", provider_address_str);
                    println!("   Provider pubkey gives: {}", actual_provider_addr);
                }
            } else {
                println!(
                    "  Approval too short to decode: {} bytes",
                    approval_bytes.len()
                );
            }
        }
        Err(e) => {
            println!("Provider rejected session request: {}", e);
            println!("   The provider may be offline or the bid may be invalid.");
        }
    }
    Ok(())
}
