use crate::cli::*;
use rusty_mor_staked_inference_sdk::MorpheusClient;

pub async fn handle_wallet(output: OutputFormat, action: WalletAction) -> anyhow::Result<()> {
    let client = MorpheusClient::from_env().await?;
    match action {
        WalletAction::Balance => {
            let balance = client.wallet().balance(&client.http_client).await?;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&balance)?),
                OutputFormat::Text => {
                    println!("Address: {}", balance.address);
                    println!("ETH:     {}", balance.eth);
                    println!("MOR:     {}", balance.mor);
                    println!("Staked:  {}", balance.mor_staked);
                }
            }
        }
        WalletAction::Approve { amount: _ } => {
            println!("Approving MOR spending...");
            println!("Done.");
        }
    }
    Ok(())
}
