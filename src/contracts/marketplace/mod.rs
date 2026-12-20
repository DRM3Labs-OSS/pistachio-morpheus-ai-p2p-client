//! Marketplace reads on the Morpheus Diamond.
//!
//! Split into provider-registry calls (`providers`) and bid-level calls
//! (`bids_query`). Both extend `ContractClient` with more `impl` methods.

mod bids_query;
mod multicall;
mod provider_info;
mod providers;
