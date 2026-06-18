//! Provider prompt flows.
//!
//! - `send` — core init + prompt (`initiate_and_prompt_inner`) and the public wrappers
//! - `streaming` — streaming variant
//! - `report` — provider session report request

mod report;
mod send;
mod streaming;

use crate::error::Result;

use crate::provider::client::ProviderClient;

impl ProviderClient {
    pub async fn initiate_and_prompt(
        &self,
        provider_address: &str,
        user_address: &str,
        session_id: &str,
        bid_id: &str,
        stake: &str,
        request: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        self.initiate_and_prompt_inner(
            provider_address,
            user_address,
            session_id,
            bid_id,
            stake,
            request,
            true,
        )
        .await
    }

    pub async fn initiate_and_prompt_direct(
        &self,
        provider_address: &str,
        user_address: &str,
        session_id: &str,
        bid_id: &str,
        stake: &str,
        request: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        self.initiate_and_prompt_inner(
            provider_address,
            user_address,
            session_id,
            bid_id,
            stake,
            request,
            false,
        )
        .await
    }
}
