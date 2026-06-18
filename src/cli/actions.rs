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
