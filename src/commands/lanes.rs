use crate::cli::*;
use rusty_mor_staked_inference_sdk::MorpheusClient;

pub async fn handle_lanes(output: OutputFormat) -> anyhow::Result<()> {
    let client = MorpheusClient::from_env().await?;
    let stats = client.lane_stats().await;

    match output {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&stats)?),
        OutputFormat::Text => {
            println!("Global: {}/{} active", stats.active, stats.max);
            println!();
            for (model, lane_stats) in &stats.by_model {
                println!("  {}: {}/{}", model, lane_stats.active, lane_stats.max);
            }
        }
    }
    Ok(())
}
