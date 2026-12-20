//! Top-level clap `Cli` parser, output format, and the `Commands` enum.

use clap::{Parser, Subcommand};

use super::actions::{
    CatalogAction, ConfigAction, GroupsAction, KeysAction, ProviderAction, SessionAction,
    WalletAction,
};

#[derive(Parser)]
#[command(name = "pistachio")]
#[command(about = "Pistachio - Local AI gateway for Morpheus decentralized inference")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Output format: json or text
    #[arg(long, default_value = "text")]
    pub output: OutputFormat,
}

#[derive(Clone, Copy, Default, clap::ValueEnum)]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Wallet operations
    Wallet {
        #[command(subcommand)]
        action: WalletAction,
    },

    /// Session operations
    Session {
        #[command(subcommand)]
        action: SessionAction,
    },

    /// Model catalog operations
    Catalog {
        #[command(subcommand)]
        action: CatalogAction,
    },

    /// Chat completion
    Chat {
        /// The prompt to send
        prompt: Option<String>,

        /// Model to use
        #[arg(short, long, default_value = "llama-3.3-70b")]
        model: String,

        /// Read prompt from stdin
        #[arg(long)]
        stdin: bool,

        /// Maximum tokens to generate
        #[arg(long, default_value = "1000")]
        max_tokens: u32,

        /// Stream response
        #[arg(long)]
        stream: bool,
    },

    /// Benchmark inference throughput against a gateway
    Benchmark {
        /// Gateway URL
        #[arg(
            long,
            default_value = "http://localhost:19377",
            env = "PISTACHIO_BENCHMARK_URL"
        )]
        url: String,

        /// Max output tokens per request
        #[arg(long, default_value = "512")]
        max_tokens: u32,

        /// Test duration per model in seconds
        #[arg(long, default_value = "60")]
        duration: u64,

        /// Max models to test
        #[arg(long, default_value = "4")]
        max_models: usize,

        /// Lanes to claim per model (0 = all available)
        #[arg(long, default_value = "1")]
        lanes: usize,

        /// Per-request timeout in milliseconds
        #[arg(long, default_value = "180000")]
        timeout: u64,

        /// Delay between requests in milliseconds
        #[arg(long, default_value = "0")]
        delay: u64,

        /// Models to test (comma-separated, auto-detect if omitted)
        #[arg(long)]
        models: Option<String>,

        /// API key (falls back to PISTACHIO_API_KEY or GATEWAY_API_KEY env)
        #[arg(long, env = "PISTACHIO_API_KEY")]
        api_key: Option<String>,

        /// Write structured JSON results to file
        #[arg(long)]
        output: Option<String>,
    },

    /// Readiness check — wallet, RPC, ETH, MOR, sessions, providers
    Doctor,

    /// Show lane statistics
    Lanes,

    /// Show version and configuration
    Info,

    /// Start HTTP server (persistent, fast responses)
    #[cfg(feature = "server")]
    Serve {
        /// Port to listen on
        #[arg(short, long, default_value = "19377", env = "PISTACHIO_PORT")]
        port: u16,
    },

    /// Start inference gateway (API-only, auth required)
    #[cfg(feature = "server")]
    Gateway {
        /// Port to listen on
        #[arg(short, long, default_value = "19377", env = "PISTACHIO_PORT")]
        port: u16,

        /// API key (required for gateway mode)
        #[arg(long, env = "GATEWAY_API_KEY")]
        api_key: Option<String>,
    },

    /// Run a local cached Base JSON-RPC proxy backed by Pistachio's free RPC fleet
    #[cfg(feature = "server")]
    RpcProxy {
        /// HTTP bind address for the local JSON-RPC 2.0 proxy
        #[arg(long, default_value = "127.0.0.1:8545")]
        listen: String,
    },

    /// Run or manage a Morpheus Provider node (proxy any OpenAI-compatible API)
    #[cfg(feature = "cli")]
    Provider {
        #[command(subcommand)]
        action: ProviderAction,
    },

    /// Manage configuration (~/.pistachio/config.toml)
    #[cfg(feature = "cli")]
    #[command(name = "config")]
    MorConfig {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Manage API keys (~/.pistachio/keys.db)
    #[cfg(feature = "cli")]
    Keys {
        #[command(subcommand)]
        action: KeysAction,
    },

    /// Manage API key groups
    #[cfg(feature = "cli")]
    Groups {
        #[command(subcommand)]
        action: GroupsAction,
    },

    /// Uninstall Pistachio (remove binary, config, cached data)
    #[cfg(feature = "cli")]
    Uninstall {
        /// Keep wallet config and keys (private key, signer mnemonic, API keys)
        #[arg(long)]
        keep_keys: bool,
    },
}
