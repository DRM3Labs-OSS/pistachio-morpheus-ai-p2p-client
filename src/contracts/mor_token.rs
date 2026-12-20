//! MOR ERC-20 token interactions.
//!
//! Balances, approvals, allowance checks for the MOR token on Base.
//! These operations use multi-RPC fallback to handle rate limits.
//!
//! MOR token methods are available on both client types:
//! - [`ContractClient::get_mor_balance`](super::ContractClient::get_mor_balance) — read-only balance check
//! - [`SigningContractClient::get_mor_balance`](super::SigningContractClient::get_mor_balance) — signing client balance
//! - [`SigningContractClient::approve_mor`](super::SigningContractClient::approve_mor) — approve spending
//! - [`SigningContractClient::get_mor_allowance`](super::SigningContractClient::get_mor_allowance) — check allowance
//!
//! MOR Token: 0x7431aDa8a591C955a994a21710752EF9b882b8e3 (Base mainnet)

// MOR ERC-20 methods are implemented directly on ContractClient (diamond.rs)
// and SigningContractClient (signing.rs) since they need access to provider
// and address fields on those structs. This module exists as a namespace marker
// and documentation anchor.
