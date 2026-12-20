//! Pistachio — Local AI gateway for Morpheus decentralized inference.
//!
//! Single binary for staked AI inference on the Morpheus network.
//! Build from source: `cargo build --release` (binary at target/release/pistachio).

mod cli;
mod commands;
#[cfg(feature = "server")]
mod gateway;
#[cfg(feature = "server")]
mod server;

use clap::Parser;
use cli::*;
use pistachio::init_tracing;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();

    // Load ~/.pistachio/config.toml values as env var defaults
    apply_config_file();

    let cli = Cli::parse();

    match cli.command {
        Commands::Wallet { action } => commands::handle_wallet(cli.output, action).await,
        Commands::Session { action } => commands::handle_session(cli.output, action).await,
        Commands::Catalog { action } => commands::handle_catalog(cli.output, action).await,
        Commands::Chat {
            prompt,
            model,
            stdin,
            max_tokens,
            stream: _,
        } => commands::handle_chat(cli.output, prompt, model, stdin, max_tokens).await,
        Commands::Benchmark {
            url,
            max_tokens,
            duration,
            max_models,
            lanes,
            timeout,
            delay,
            models,
            api_key,
            output,
        } => {
            commands::handle_benchmark(
                url, max_tokens, duration, max_models, lanes, timeout, delay, models, api_key,
                output,
            )
            .await
        }
        Commands::Doctor => commands::handle_doctor(cli.output).await,
        Commands::Lanes => commands::handle_lanes(cli.output).await,
        Commands::Info => commands::handle_info(cli.output).await,
        #[cfg(feature = "server")]
        Commands::Serve { port } => server::run(port).await,
        #[cfg(feature = "server")]
        Commands::Gateway { port, api_key } => gateway::run(port, api_key).await,
        #[cfg(feature = "server")]
        Commands::RpcProxy { listen } => pistachio::rpc::proxy::serve_rpc_proxy(&listen).await,
        #[cfg(feature = "cli")]
        Commands::Provider { action } => commands::handle_provider(cli.output, action).await,
        #[cfg(feature = "cli")]
        Commands::Keys { action } => commands::handle_keys(cli.output, action).await,
        #[cfg(feature = "cli")]
        Commands::Groups { action } => commands::handle_groups(cli.output, action).await,
        #[cfg(feature = "cli")]
        Commands::MorConfig { action } => commands::handle_config(action).await,
        #[cfg(feature = "cli")]
        Commands::Uninstall { keep_keys } => commands::handle_uninstall(keep_keys).await,
    }
}
