use super::types::*;
use crate::logs::{self, LogCategory, LogEntry, LogLevel};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

pub(crate) const MAX_LOG: usize = 500;
pub(crate) const TICK_INTERVAL_MS: u64 = 30_000;
pub(crate) const BACKOFF_BASE_MS: u64 = 15_000;

pub(crate) struct FailureState {
    count: u32,
    backoff_until: u64,
}

pub struct PlanManager {
    pub(crate) state: ManagerState,
    pub(crate) plan: Option<StakePlan>,
    pub(crate) model_statuses: Vec<ModelPlanStatus>,
    pub(crate) log: VecDeque<PlanLogEntry>,
    pub(crate) failures: HashMap<String, FailureState>,
    pub(crate) last_tick_at: u64,
    tick_handle: Option<tokio::task::JoinHandle<()>>,
}

impl Default for PlanManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PlanManager {
    pub fn new() -> Self {
        Self {
            state: ManagerState::Idle,
            plan: None,
            model_statuses: Vec::new(),
            log: VecDeque::new(),
            failures: HashMap::new(),
            last_tick_at: 0,
            tick_handle: None,
        }
    }

    pub fn start(client_port: u16, manager: Arc<RwLock<PlanManager>>) {
        let set_manager = Arc::clone(&manager);
        let rt_manager = Arc::clone(&manager);
        tokio::spawn(async move {
            {
                let mut mgr = set_manager.write().await;
                if let Some(handle) = mgr.tick_handle.take() {
                    handle.abort();
                }
            }
            let handle = tokio::spawn(async move {
                super::tick::tick_loop(client_port, rt_manager).await;
            });
            let mut mgr = set_manager.write().await;
            mgr.state = ManagerState::Running;
            mgr.tick_handle = Some(handle);
        });
    }

    pub fn stop(&mut self) {
        if let Some(handle) = self.tick_handle.take() {
            handle.abort();
        }
        self.state = ManagerState::Idle;
        self.plan = None;
        self.model_statuses.clear();
        self.failures.clear();
    }

    pub fn set_plan(&mut self, plan: StakePlan) {
        self.failures.clear();
        self.model_statuses.clear();
        self.plan = Some(plan);
    }

    pub fn get_status(&self) -> PlanStatus {
        let next_tick = self.last_tick_at + TICK_INTERVAL_MS;
        PlanStatus {
            state: self.state.clone(),
            plan: self.plan.clone(),
            model_statuses: self.model_statuses.clone(),
            log: self.log.iter().cloned().collect(),
            last_tick_at: self.last_tick_at,
            next_tick_at: next_tick,
            tick_interval_ms: TICK_INTERVAL_MS,
        }
    }

    pub fn get_log(&self, limit: usize) -> Vec<PlanLogEntry> {
        let skip = if self.log.len() > limit {
            self.log.len() - limit
        } else {
            0
        };
        self.log.iter().skip(skip).cloned().collect()
    }

    pub fn get_templates() -> Vec<PlanTemplate> {
        super::templates::stock_templates()
    }

    pub(crate) fn push_log(&mut self, entry: PlanLogEntry) {
        self.log.push_back(entry);
        while self.log.len() > MAX_LOG {
            self.log.pop_front();
        }
    }

    pub(crate) fn record_failure(&mut self, model_id: &str) {
        let now = now_millis();
        let fs = self
            .failures
            .entry(model_id.to_string())
            .or_insert(FailureState {
                count: 0,
                backoff_until: 0,
            });
        fs.count += 1;
        let backoff = (BACKOFF_BASE_MS * 2u64.pow(fs.count.min(5) - 1)).min(300_000);
        fs.backoff_until = now + backoff;
    }

    pub(crate) fn is_backed_off(&self, model_id: &str) -> bool {
        if let Some(fs) = self.failures.get(model_id) {
            let now = now_millis();
            if now < fs.backoff_until {
                return true;
            }
        }
        false
    }

    pub(crate) fn failure_count(&self, model_id: &str) -> u32 {
        self.failures.get(model_id).map(|f| f.count).unwrap_or(0)
    }

    pub(crate) fn clear_failure(&mut self, model_id: &str) {
        self.failures.remove(model_id);
    }
}

pub(crate) fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn log_action(
    manager: &Arc<RwLock<PlanManager>>,
    action: &str,
    model_id: &str,
    display_name: &str,
    message: &str,
    mor_amount: Option<f64>,
    success: bool,
    error: Option<String>,
    tx_hash: Option<String>,
) {
    let entry = PlanLogEntry {
        timestamp: now_millis(),
        action: action.to_string(),
        model_id: model_id.to_string(),
        display_name: display_name.to_string(),
        message: message.to_string(),
        mor_amount,
        success,
        error,
        tx_hash,
    };

    let level = if success {
        LogLevel::Info
    } else {
        LogLevel::Warn
    };
    logs::log(LogEntry::new(level, LogCategory::Plan, message)).await;

    let mut mgr = manager.write().await;
    mgr.push_log(entry);
}
