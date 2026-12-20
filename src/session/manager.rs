use super::manager_guards::RefreshPauseGuard;
pub use super::manager_guards::{
    BackgroundRefreshHandle, SessionManagerStats, SessionReleaseGuard,
};
use super::{Session, SessionPool};
use crate::contracts::ContractClient;
use crate::error::Result;
use crate::wallet::Wallet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct SessionManager {
    pub(crate) pool: Arc<RwLock<SessionPool>>,
    pub(crate) refresh_running: Arc<AtomicBool>,
    pub(crate) next_refresh: Arc<AtomicU64>,
    pub(crate) last_refresh: Arc<AtomicU64>,
    pub(crate) refresh_count: Arc<AtomicU64>,
    pub(crate) restake_enabled: Arc<AtomicBool>,
    pub(crate) reclaim_mode: Arc<AtomicU8>,
    pub(crate) receipt_store: Arc<std::sync::OnceLock<Arc<crate::receipt_store::ReceiptStore>>>,
    pub(crate) refresh_paused: Arc<AtomicBool>,
    pub(crate) auto_reclaim_enabled: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ReclaimMode {
    Auto = 0,
    Manual = 1,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            pool: Arc::new(RwLock::new(SessionPool::new())),
            refresh_running: Arc::new(AtomicBool::new(false)),
            next_refresh: Arc::new(AtomicU64::new(0)),
            last_refresh: Arc::new(AtomicU64::new(0)),
            refresh_count: Arc::new(AtomicU64::new(0)),
            restake_enabled: Arc::new(AtomicBool::new(false)),
            reclaim_mode: Arc::new(AtomicU8::new(ReclaimMode::Auto as u8)),
            receipt_store: Arc::new(std::sync::OnceLock::new()),
            refresh_paused: Arc::new(AtomicBool::new(false)),
            auto_reclaim_enabled: Arc::new(AtomicBool::new(true)),
        }
    }

    pub fn pause_refresh(&self) {
        self.refresh_paused.store(true, Ordering::SeqCst);
        tracing::info!("Background refresh paused (reclaim in progress)");
    }

    pub fn resume_refresh(&self) {
        self.refresh_paused.store(false, Ordering::SeqCst);
        tracing::info!("Background refresh resumed");
    }

    pub fn is_refresh_paused(&self) -> bool {
        self.refresh_paused.load(Ordering::SeqCst)
    }

    pub fn refresh_pause_guard(self: &Arc<Self>) -> RefreshPauseGuard {
        self.pause_refresh();
        RefreshPauseGuard {
            manager: Arc::clone(self),
        }
    }
}

impl SessionManager {
    pub fn set_restake_enabled(&self, enabled: bool) {
        self.restake_enabled.store(enabled, Ordering::SeqCst);
        tracing::info!("Background restake_enabled set to {}", enabled);
    }

    pub fn is_restake_enabled(&self) -> bool {
        self.restake_enabled.load(Ordering::SeqCst)
    }

    pub fn restake_enabled_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.restake_enabled)
    }

    pub fn reclaim_mode(&self) -> ReclaimMode {
        match self.reclaim_mode.load(Ordering::SeqCst) {
            1 => ReclaimMode::Manual,
            _ => ReclaimMode::Auto,
        }
    }

    pub fn set_receipt_store(&self, store: Arc<crate::receipt_store::ReceiptStore>) {
        let _ = self.receipt_store.set(store);
    }

    pub fn set_reclaim_auto(&self) {
        self.reclaim_mode
            .store(ReclaimMode::Auto as u8, Ordering::SeqCst);
        tracing::info!("Reclaim mode: Auto (background tick closes expired sessions)");
    }

    pub fn set_reclaim_manual(&self) {
        self.reclaim_mode
            .store(ReclaimMode::Manual as u8, Ordering::SeqCst);
        tracing::info!("Reclaim mode: Manual (user clicks Reclaim All)");
    }

    pub fn reclaim_mode_handle(&self) -> Arc<AtomicU8> {
        Arc::clone(&self.reclaim_mode)
    }

    pub fn auto_reclaim_enabled(&self) -> bool {
        self.auto_reclaim_enabled.load(Ordering::SeqCst)
    }

    pub fn set_auto_reclaim(&self, enabled: bool) {
        self.auto_reclaim_enabled.store(enabled, Ordering::SeqCst);
        tracing::info!("Auto-reclaim: {}", if enabled { "ON" } else { "OFF" });
    }

    pub fn auto_reclaim_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.auto_reclaim_enabled)
    }

    pub async fn load_from_cache_or_contracts(
        wallet: &Wallet,
        contracts: &ContractClient,
        cache_url: &str,
    ) -> Result<Self> {
        let pool = SessionPool::load_from_cache_or_contracts(wallet, contracts, cache_url).await?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        Ok(Self {
            pool: Arc::new(RwLock::new(pool)),
            refresh_running: Arc::new(AtomicBool::new(false)),
            next_refresh: Arc::new(AtomicU64::new(0)),
            last_refresh: Arc::new(AtomicU64::new(now)),
            refresh_count: Arc::new(AtomicU64::new(1)),
            restake_enabled: Arc::new(AtomicBool::new(false)),
            reclaim_mode: Arc::new(AtomicU8::new(ReclaimMode::Auto as u8)),
            receipt_store: Arc::new(std::sync::OnceLock::new()),
            refresh_paused: Arc::new(AtomicBool::new(false)),
            auto_reclaim_enabled: Arc::new(AtomicBool::new(true)),
        })
    }

    pub async fn load_from_contracts(wallet: &Wallet, contracts: &ContractClient) -> Result<Self> {
        let pool = SessionPool::load_from_contracts(wallet, contracts).await?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        Ok(Self {
            pool: Arc::new(RwLock::new(pool)),
            refresh_running: Arc::new(AtomicBool::new(false)),
            next_refresh: Arc::new(AtomicU64::new(0)),
            last_refresh: Arc::new(AtomicU64::new(now)),
            refresh_count: Arc::new(AtomicU64::new(1)),
            restake_enabled: Arc::new(AtomicBool::new(false)),
            reclaim_mode: Arc::new(AtomicU8::new(ReclaimMode::Auto as u8)),
            receipt_store: Arc::new(std::sync::OnceLock::new()),
            refresh_paused: Arc::new(AtomicBool::new(false)),
            auto_reclaim_enabled: Arc::new(AtomicBool::new(true)),
        })
    }

    pub async fn pool(&self) -> tokio::sync::RwLockReadGuard<'_, SessionPool> {
        self.pool.read().await
    }

    pub async fn pool_mut(&self) -> tokio::sync::RwLockWriteGuard<'_, SessionPool> {
        self.pool.write().await
    }

    pub async fn stats(&self) -> SessionManagerStats {
        let pool = self.pool.read().await;
        SessionManagerStats {
            total_sessions: pool.total(),
            models: pool.sessions.len(),
            sessions_by_model: pool.stats_by_model(),
            refresh_running: self.refresh_running.load(Ordering::SeqCst),
            last_refresh: self.last_refresh.load(Ordering::SeqCst),
            next_refresh: self.next_refresh.load(Ordering::SeqCst),
            refresh_count: self.refresh_count.load(Ordering::SeqCst),
        }
    }

    pub async fn refresh(&self, wallet: &Wallet, _contracts: &ContractClient) -> Result<()> {
        let cache_url = String::new();
        let new_pool =
            SessionPool::load_from_cache_or_contracts(wallet, _contracts, &cache_url).await?;

        let mut pool = self.pool.write().await;
        pool.merge_from(new_pool);

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.last_refresh.store(now, Ordering::SeqCst);
        self.refresh_count.fetch_add(1, Ordering::SeqCst);

        Ok(())
    }

    pub async fn add_session_local(&self, mut session: Session) {
        session.source = super::SessionSource::Local;
        let mut pool = self.pool.write().await;
        pool.add_session(session);
    }

    pub async fn claim(&self, model_id: &str) -> Option<String> {
        let mut pool = self.pool.write().await;
        pool.claim(model_id)
    }

    pub async fn release(&self, session_id: &str) {
        let mut pool = self.pool.write().await;
        pool.release(session_id);
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_reclaim_defaults_to_enabled_and_auto_mode() {
        let mgr = SessionManager::new();
        assert!(mgr.auto_reclaim_enabled());
        assert_eq!(mgr.reclaim_mode(), ReclaimMode::Auto);
    }
}
