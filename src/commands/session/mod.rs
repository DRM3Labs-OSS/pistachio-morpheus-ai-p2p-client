mod open;
mod test_flow;

use crate::cli::*;
use pistachio::{hex_to_bytes32, MorpheusClient, SigningContractClient};

use open::open_session;
use test_flow::test_session;

pub async fn handle_session(output: OutputFormat, action: SessionAction) -> anyhow::Result<()> {
    let client = MorpheusClient::from_env().await?;
    match action {
        SessionAction::List => {
            let stats = client.session_stats().await;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&stats)?),
                OutputFormat::Text => {
                    let total: usize = stats.values().sum();
                    println!("Total sessions: {}", total);
                    println!();
                    for (model, count) in stats {
                        println!("  {}: {}", model, count);
                    }
                }
            }
        }
        SessionAction::Open {
            model,
            stake,
            bid_id,
        } => {
            open_session(&client, output, model, stake, bid_id).await?;
        }
        SessionAction::Close { session } => {
            let signing_client = SigningContractClient::new(
                &pistachio::rpc::next_write_rpc(),
                client.config.private_key.as_deref().unwrap_or(""),
                &client.config.diamond_address,
                &client.config.mor_token_address,
            )
            .await?;

            println!("Closing session: {}", session);
            let session_id = hex_to_bytes32(&session)?;
            let session_info = signing_client.get_session(session_id).await?;
            if !session_info.closed_at.is_zero() {
                return Err(anyhow::anyhow!("Session is already closed"));
            }

            let tx_hash = signing_client.close_session(session_id).await?;

            match output {
                OutputFormat::Json => {
                    println!(
                        "{}",
                        serde_json::json!({
                            "success": true,
                            "sessionId": session,
                            "txHash": tx_hash
                        })
                    );
                }
                OutputFormat::Text => {
                    println!("Session closed successfully!");
                    println!("  Transaction: {}", tx_hash);
                }
            }
        }
        SessionAction::RenewAll => {
            println!("Renewing expiring sessions...");
            let pool = client.session_manager.pool().await;
            let expiring = pool.sessions_needing_renewal(3600);
            if expiring.is_empty() {
                println!("No sessions need renewal.");
            } else {
                println!("Found {} sessions needing renewal", expiring.len());
                println!("Note: Auto-renewal not yet implemented. Close and reopen manually.");
            }
        }
        SessionAction::Test {
            model,
            stake,
            bid_id,
        } => {
            test_session(&client, model, stake, bid_id).await?;
        }
    }
    Ok(())
}

fn stake_amount(value: &str) -> anyhow::Result<alloy::primitives::U256> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    anyhow::ensure!(
        !whole.is_empty()
            && fraction.len() <= 18
            && whole
                .bytes()
                .chain(fraction.bytes())
                .all(|b| b.is_ascii_digit()),
        "Expected a positive decimal MOR amount with at most 18 decimal places"
    );
    let amount = alloy::primitives::utils::parse_ether(value)?;
    anyhow::ensure!(!amount.is_zero(), "Stake must be positive");
    Ok(amount)
}

fn matches_bid(id: &str, requested: &Option<String>) -> bool {
    requested
        .as_ref()
        .is_none_or(|wanted| id.eq_ignore_ascii_case(wanted))
}

#[cfg(test)]
mod tests {
    #[test]
    fn exact_stake_and_bid() {
        assert_eq!(
            super::stake_amount("0.753324").unwrap().to_string(),
            "753324000000000000"
        );
        for bad in ["0", "-1", "NaN", "1e3", "0.0000000000000000001"] {
            assert!(super::stake_amount(bad).is_err());
        }
        assert!(super::matches_bid("0xAB", &Some("0xab".into())));
        assert!(!super::matches_bid("0xAB", &Some("0xcd".into())));
    }
}
