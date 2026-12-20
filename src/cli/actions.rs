//! Subcommand action enums (wallet/session/catalog/config/keys/groups).

use clap::Subcommand;

#[derive(Subcommand)]
pub enum WalletAction {
    /// Show wallet balances
    Balance,
    /// Approve MOR spending
    Approve {
        /// Amount to approve (empty = max)
        amount: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum SessionAction {
    /// List active sessions
    List,
    /// Open a new session (stake MOR)
    Open {
        /// Model ID or name
        model: String,
        /// Amount of MOR to stake (default: 1)
        #[arg(short, long, default_value = "1")]
        stake: String,
        /// Require this exact bid instead of the cheapest offer
        #[arg(long)]
        bid_id: Option<String>,
    },
    /// Close a session (unstake)
    Close {
        /// Session ID (hex string starting with 0x)
        #[arg(long)]
        session: String,
    },
    /// Renew expiring sessions
    RenewAll,
    /// Test session approval flow (no actual staking)
    Test {
        /// Require this exact bid instead of the cheapest offer
        #[arg(long)]
        bid_id: Option<String>,
        /// Amount in MOR for the off-chain request
        #[arg(short, long, default_value = "2")]
        stake: String,
        /// Model ID or name
        model: String,
    },
}

#[derive(Subcommand)]
pub enum CatalogAction {
    /// List available models
    List,
    /// Refresh catalog from chain
    Refresh,
    /// Probe models to check health
    Probe {
        /// Specific model to probe (empty = all)
        model: Option<String>,
        /// Number of probe requests per model
        #[arg(short, long, default_value = "3")]
        count: u32,
    },
    /// Filter models by criteria
    Filter {
        /// Filter by family (llama, qwen, mistral, etc.)
        #[arg(long)]
        family: Option<String>,
        /// Minimum size (tiny, small, medium, large, xlarge, massive)
        #[arg(long)]
        size_min: Option<String>,
        /// Require healthy status
        #[arg(long)]
        healthy: bool,
        /// Require available capacity
        #[arg(long)]
        capacity: bool,
    },
}

#[derive(Subcommand)]
pub enum ConfigAction {
    /// Show current configuration
    Show,
    /// Set a config value
    Set {
        /// Key to set (private-key, rpc-url, api-key, port, cache-url)
        key: String,
        /// Value (omit for interactive prompt on sensitive keys)
        value: Option<String>,
    },
    /// Reset configuration (removes ~/.pistachio/config.toml)
    Reset,
    /// Show config file path
    Path,
}

#[derive(Subcommand)]
pub enum KeysAction {
    /// Create a new API key
    Create {
        /// Human-readable label for the key holder
        name: String,
        /// Assign to a group (name or ID)
        #[arg(long)]
        group: Option<String>,
        /// Notes (e.g., "equity deal", "beta tester")
        #[arg(long)]
        notes: Option<String>,
        /// Role: admin or inference (default: inference)
        #[arg(long, default_value = "inference")]
        role: String,
    },
    /// List API keys
    List {
        /// Include revoked keys
        #[arg(long)]
        all: bool,
        /// Filter by group
        #[arg(long)]
        group: Option<String>,
    },
    /// Revoke an API key
    Revoke {
        /// Key value (pst_...) or key name
        key: String,
    },
    /// Show key database path
    Path,
}

#[derive(Subcommand)]
pub enum GroupsAction {
    /// Create a new group
    Create {
        /// Group name (e.g., "acme-corp", "beta-testers")
        name: String,
        /// Notes
        #[arg(long)]
        notes: Option<String>,
    },
    /// List all groups
    List,
}

#[derive(Subcommand)]
pub enum ProviderAction {
    /// Generate a starter provider.toml config (proxying any OpenAI-compatible API)
    Init {
        /// Output path for the starter config file
        #[arg(short, long, default_value = "provider.toml")]
        path: std::path::PathBuf,
        /// Overwrite existing file
        #[arg(long)]
        force: bool,
    },
    /// Run the Morpheus Provider MOR-RPC TCP node proxying to an OpenAI-compatible API
    Serve {
        /// Path to provider.toml config file
        #[arg(short, long)]
        config: Option<std::path::PathBuf>,
        /// Override MOR-RPC TCP listen address (e.g. 0.0.0.0:3333)
        #[arg(long)]
        listen: Option<String>,
        /// Optional HTTP health/status listen address (e.g. 127.0.0.1:3334)
        #[arg(long)]
        health_listen: Option<String>,
        /// Upstream OpenAI-compatible /v1 base URL (when running without --config)
        #[arg(long)]
        upstream_url: Option<String>,
        /// Upstream model ID (when running without --config)
        #[arg(long)]
        upstream_model: Option<String>,
        /// Morpheus model name to advertise (defaults to --upstream-model)
        #[arg(long)]
        morpheus_model: Option<String>,
        /// On-chain bid ID (0x...)
        #[arg(long)]
        bid_id: Option<String>,
        /// Maximum concurrent inference streams
        #[arg(long)]
        max_concurrent: Option<usize>,
        /// Skip on-chain Base Diamond session verification (offline local testing ONLY)
        #[arg(long)]
        skip_chain_verify: bool,
    },
    /// Inspect on-chain provider registration, active bids, balances, and upstream health
    Status {
        /// Optional provider.toml config file
        #[arg(short, long)]
        config: Option<std::path::PathBuf>,
        /// Provider address (0x...); defaults to wallet derived from PROVIDER_PRIVATE_KEY
        #[arg(long)]
        address: Option<String>,
    },
    /// Register (or update) this provider on Base Diamond ProviderRegistry
    Register {
        /// Public TCP host:port advertised on-chain (e.g. node.example.com:3333)
        #[arg(long)]
        endpoint: String,
        /// Additional MOR to stake (e.g. 100.0; 0 to update endpoint only)
        #[arg(long, default_value = "0")]
        stake: f64,
        /// Optional provider.toml config file
        #[arg(short, long)]
        config: Option<std::path::PathBuf>,
        /// Print transaction parameters without sending a live Base transaction
        #[arg(long)]
        dry_run: bool,
    },
    /// Post a model bid on Base Diamond Marketplace
    PostBid {
        /// Morpheus model name (e.g. llama-3.3-70b) or 0x... bytes32 model ID
        #[arg(long)]
        model: String,
        /// Price in MOR per day (e.g. 0.5)
        #[arg(long)]
        price_per_day: f64,
        /// Optional provider.toml config file
        #[arg(short, long)]
        config: Option<std::path::PathBuf>,
        /// Print transaction parameters without sending a live Base transaction
        #[arg(long)]
        dry_run: bool,
    },
    /// Delete (retract) an active model bid on Base Diamond Marketplace
    DeleteBid {
        /// On-chain 32-byte bid ID (0x...)
        #[arg(long)]
        bid_id: String,
        /// Optional provider.toml config file
        #[arg(short, long)]
        config: Option<std::path::PathBuf>,
        /// Print transaction parameters without sending a live Base transaction
        #[arg(long)]
        dry_run: bool,
    },
}
