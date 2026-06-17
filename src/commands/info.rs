use crate::cli::*;

pub async fn handle_info(_output: OutputFormat) -> anyhow::Result<()> {
    println!("pistachio v{}", env!("CARGO_PKG_VERSION"));
    println!();

    let config = rusty_mor_staked_inference_sdk::Config::from_env()?;
    if let Some(ref addr) = config.wallet_address {
        println!("Wallet:  {}", addr);
    } else {
        println!("Wallet:  not configured");
        println!("  Run: pistachio config set private-key");
    }
    if config.has_user_rpc() {
        println!("RPC:     configured");
    } else {
        println!("RPC:     not configured");
        println!(
            "  Run: pistachio config set rpc-url https://base-mainnet.g.alchemy.com/v2/YOUR_KEY"
        );
    }
    println!("Config:  {}", config.config_path().display());
    Ok(())
}
