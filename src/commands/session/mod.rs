mod open;
mod test_flow;

use crate::cli::*;
use rusty_mor_staked_inference_sdk::{hex_to_bytes32, MorpheusClient, SigningContractClient};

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
        SessionAction::Open { model, stake } => {
            open_session(&client, output, model, stake).await?;
        }
        SessionAction::Close { session } => {
            let signing_client = SigningContractClient::new(
                &rusty_mor_staked_inference_sdk::rpc::next_write_rpc(),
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
        SessionAction::Test { model } => {
            test_session(&client, model).await?;
        }
    }
    Ok(())
}
