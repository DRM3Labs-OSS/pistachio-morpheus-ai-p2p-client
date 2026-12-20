//! CLI command handlers for all subcommands except serve/gateway.

mod benchmark;
mod catalog;
mod chat;
mod config;
mod doctor;
mod info;
mod keys;
mod lanes;
mod provider;
mod session;
mod uninstall;
mod wallet;

pub use benchmark::handle_benchmark;
pub use catalog::handle_catalog;
pub use chat::handle_chat;
pub use config::handle_config;
pub use doctor::handle_doctor;
pub use info::handle_info;
pub use keys::{handle_groups, handle_keys};
pub use lanes::handle_lanes;
pub use provider::handle_provider;
pub use session::handle_session;
pub use uninstall::handle_uninstall;
pub use wallet::handle_wallet;
