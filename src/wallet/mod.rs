pub mod accounting;
pub mod chain_cache;
pub mod chain_fetch;
pub mod chain_reader;
pub mod chain_wallet;
pub mod wallet_struct;

pub use accounting::{AccountingView, CacheSession};
pub use chain_cache::{ChainSessionCache, ChainSessionSnapshot};
pub use chain_fetch::{balance_from_chain, stake_from_chain, ChainStakeData};
pub use chain_reader::{
    BalanceSource, EnumeratedSession, SessionEnumeration, WalletReader, WalletState,
};
pub use chain_wallet::{fetch_wallet_full, wallet_from_chain, ChainWalletData, WalletCache};
pub use wallet_struct::Wallet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WalletBalance {
    pub address: String,
    pub eth: String,
    pub mor: String,
    pub mor_allowance: String,
    pub mor_staked: String,
}
