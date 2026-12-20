use std::sync::Arc;

use crate::contracts;
use crate::error::Result;
use crate::inference;
use crate::lane;
use crate::rpc;
use crate::session::SessionManagerStats;
use crate::wallet;

use super::types::MorpheusClient;

impl MorpheusClient {
    pub fn wallet(&self) -> &wallet::Wallet {
        &self.wallet
    }

    pub async fn get_signing_client(&self) -> Option<Arc<contracts::SigningContractClient>> {
        self.signing_client.read().await.clone()
    }

    pub async fn reset_signing_client(&self) -> Result<()> {
        let pk =
            self.config.private_key.as_deref().ok_or_else(|| {
                crate::error::Error::config("No private key configured".to_string())
            })?;
        let url = rpc::next_write_rpc();
        let sc = contracts::SigningContractClient::new(
            &url,
            pk,
            &self.config.diamond_address,
            &self.config.mor_token_address,
        )
        .await?;
        tracing::info!(
            "Signing client reset (nonce re-read from chain via {})",
            &url[..url.len().min(35)]
        );
        let mut guard = self.signing_client.write().await;
        *guard = Some(Arc::new(sc));
        Ok(())
    }

    pub async fn auto_reset_nonce_on_error(&self, error: &str) -> bool {
        let is_nonce_error = error.contains("nonce too low")
            || error.contains("nonce too high")
            || error.contains("replacement transaction underpriced")
            || error.contains("already known")
            || error.contains("NONCE_EXPIRED");
        if is_nonce_error {
            tracing::warn!(
                "Nonce error detected ({}), resetting signing client",
                &error[..error.len().min(80)]
            );
            if let Err(e) = self.reset_signing_client().await {
                tracing::error!("Auto nonce reset failed: {}", e);
            }
        }
        is_nonce_error
    }

    pub async fn lane_stats(&self) -> lane::GlobalStats {
        self.lanes.global_stats().await
    }

    pub async fn session_stats(&self) -> std::collections::HashMap<String, usize> {
        let pool = self.session_manager.pool().await;
        pool.stats_by_model()
    }

    pub async fn session_manager_stats(&self) -> SessionManagerStats {
        self.session_manager.stats().await
    }

    pub async fn chat(
        &self,
        request: inference::ChatRequest,
        trace_id: Option<String>,
    ) -> Result<inference::ChatResponse> {
        inference::chat(self, request, trace_id).await
    }

    pub async fn chat_stream(
        &self,
        request: inference::ChatRequest,
        trace_id: Option<String>,
    ) -> Result<(
        impl futures::Stream<Item = Result<inference::ChatChunk>>,
        inference::StreamMeta,
    )> {
        inference::chat_stream(self, request, trace_id).await
    }
}
