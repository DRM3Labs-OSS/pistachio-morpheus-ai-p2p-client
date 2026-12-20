//! CLI argument definitions and config file helpers.
//!
//! The clap parser + `Commands` live in `commands`, subcommand action enums
//! in `actions`, and config-file helpers in `config_file`.

mod actions;
mod commands;
mod config_file;

pub use actions::{
    CatalogAction, ConfigAction, GroupsAction, KeysAction, ProviderAction, SessionAction,
    WalletAction,
};
pub use commands::{Cli, Commands, OutputFormat};

#[cfg(feature = "cli")]
pub use config_file::{apply_config_file, config_file_path, load_config_file};
