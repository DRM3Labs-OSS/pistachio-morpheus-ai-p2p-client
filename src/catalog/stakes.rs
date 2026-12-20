use std::collections::HashMap;
use std::time::Instant;

use super::schema::WalletStake;
use super::Catalog;
use crate::contracts::ContractClient;
use crate::error::Result;

impl Catalog {
    pub async fn refresh_stakes(
        &self,
        contracts: &ContractClient,
        wallet_address: &str,
    ) -> Result<()> {
        let session_ids = match contracts.get_user_sessions(wallet_address, 0, 200).await {
            Ok(ids) => ids,
            Err(e) => {
                tracing::warn!(
                    "Could not fetch wallet stakes from contract (clearing stakes): {}",
                    e
                );
                let mut wallet_stakes = self.wallet_stakes.write().await;
                wallet_stakes.clear();
                return Ok(());
            }
        };

        let mut stakes: HashMap<String, WalletStake> = HashMap::new();

        for session_id in session_ids {
            let info = match contracts.get_session(session_id).await {
                Ok(info) => info,
                Err(_) => continue,
            };

            if !info.closed_at.is_zero() {
                continue;
            }

            let model_id = format!("0x{}", hex::encode(info.model_id));
            let ends_at: u64 = info.ends_at.try_into().unwrap_or(0);
            let session_id_hex = format!("0x{}", hex::encode(info.id));

            let stake = stakes
                .entry(model_id.clone())
                .or_insert_with(|| WalletStake::new(&model_id));
            stake.add_session(&session_id_hex, ends_at);
        }

        {
            let mut wallet_stakes = self.wallet_stakes.write().await;
            *wallet_stakes = stakes;
        }

        {
            let mut last_refresh = self.last_stake_refresh.write().await;
            *last_refresh = Instant::now();
        }

        tracing::info!(
            "Refreshed wallet stakes: {} models",
            self.wallet_stakes.read().await.len()
        );

        Ok(())
    }

    pub async fn refresh_stakes_from_pool(&self, pool: &crate::session::SessionPool) {
        let mut stakes: HashMap<String, WalletStake> = HashMap::new();

        for (model_id, sessions) in &pool.sessions {
            for session in sessions {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();

                if session.expires_at <= now {
                    continue;
                }

                let stake = stakes
                    .entry(model_id.clone())
                    .or_insert_with(|| WalletStake::new(model_id));
                stake.add_session(&session.id, session.expires_at);
            }
        }

        {
            let mut wallet_stakes = self.wallet_stakes.write().await;
            *wallet_stakes = stakes;
        }

        {
            let mut last_refresh = self.last_stake_refresh.write().await;
            *last_refresh = Instant::now();
        }

        let count = self.wallet_stakes.read().await.len();
        if count > 0 {
            tracing::info!("Refreshed wallet stakes from pool: {} models", count);
        }
    }

    pub async fn sync_stake_names(&self, hex_to_name: &std::collections::HashMap<String, String>) {
        let mut stakes = self.wallet_stakes.write().await;

        let mut named_stakes: HashMap<String, WalletStake> = HashMap::new();

        for (hex_id, stake) in stakes.iter() {
            if let Some(name) = hex_to_name.get(hex_id) {
                let mut named_stake = stake.clone();
                named_stake.model_id = name.clone();
                named_stakes.insert(name.clone(), named_stake);
            } else {
                named_stakes.insert(hex_id.clone(), stake.clone());
            }
        }

        *stakes = named_stakes;
        tracing::info!("Synced {} stake names", stakes.len());
    }

    pub async fn claim_lane(&self, model_id: &str) -> bool {
        let mut stakes = self.wallet_stakes.write().await;
        if let Some(stake) = stakes.get_mut(model_id) {
            stake.claim_lane()
        } else {
            false
        }
    }

    pub async fn release_lane(&self, model_id: &str) {
        let mut stakes = self.wallet_stakes.write().await;
        if let Some(stake) = stakes.get_mut(model_id) {
            stake.release_lane();
        }
    }
}
