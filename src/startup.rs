//! Startup progress tracking.
//!
//! Reports each initialization step so the UI splash screen can show
//! live progress as the binary loads sessions, marketplace, etc.

use serde::Serialize;
use std::sync::RwLock;

#[derive(Debug, Clone, Serialize)]
pub struct StartupStep {
    pub name: String,
    pub status: StepStatus,
    pub detail: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum StepStatus {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessState {
    Starting,
    LoadingChain,
    Ready,
    Degraded,
    ShuttingDown,
}

#[derive(Debug, Clone, Serialize)]
pub struct StartupProgress {
    pub steps: Vec<StartupStep>,
    pub done: bool,
    pub started_at: u64,
    pub elapsed_ms: u64,
    pub process_state: ProcessState,
}

static STEPS: std::sync::LazyLock<RwLock<Vec<StartupStep>>> =
    std::sync::LazyLock::new(|| RwLock::new(Vec::new()));

static PROCESS_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn state_to_u8(s: ProcessState) -> u8 {
    match s {
        ProcessState::Starting => 0,
        ProcessState::LoadingChain => 1,
        ProcessState::Ready => 2,
        ProcessState::Degraded => 3,
        ProcessState::ShuttingDown => 4,
    }
}

fn u8_to_state(v: u8) -> ProcessState {
    match v {
        1 => ProcessState::LoadingChain,
        2 => ProcessState::Ready,
        3 => ProcessState::Degraded,
        4 => ProcessState::ShuttingDown,
        _ => ProcessState::Starting,
    }
}

pub fn set_process_state(state: ProcessState) {
    PROCESS_STATE.store(state_to_u8(state), std::sync::atomic::Ordering::Relaxed);
}

pub fn get_process_state() -> ProcessState {
    u8_to_state(PROCESS_STATE.load(std::sync::atomic::Ordering::Relaxed))
}

static STARTED_AT: std::sync::LazyLock<std::sync::atomic::AtomicU64> =
    std::sync::LazyLock::new(|| std::sync::atomic::AtomicU64::new(now_ms()));

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn begin(name: &str) {
    let mut steps = STEPS.write().unwrap();
    if let Some(step) = steps.iter_mut().find(|s| s.name == name) {
        step.status = StepStatus::Running;
        step.detail = None;
        step.duration_ms = None;
    } else {
        steps.push(StartupStep {
            name: name.to_string(),
            status: StepStatus::Running,
            detail: None,
            duration_ms: None,
        });
    }
}

pub fn done(name: &str, detail: Option<String>, duration_ms: u64) {
    let mut steps = STEPS.write().unwrap();
    if let Some(step) = steps.iter_mut().find(|s| s.name == name) {
        step.status = StepStatus::Done;
        step.detail = detail;
        step.duration_ms = Some(duration_ms);
    }
}

pub fn fail(name: &str, detail: String) {
    let mut steps = STEPS.write().unwrap();
    if let Some(step) = steps.iter_mut().find(|s| s.name == name) {
        step.status = StepStatus::Failed;
        step.detail = Some(detail);
    }
}

pub fn get() -> StartupProgress {
    let steps = STEPS.read().unwrap().clone();
    let started = STARTED_AT.load(std::sync::atomic::Ordering::Relaxed);
    let all_done = !steps.is_empty()
        && steps
            .iter()
            .all(|s| s.status == StepStatus::Done || s.status == StepStatus::Failed);
    StartupProgress {
        steps,
        done: all_done,
        started_at: started,
        elapsed_ms: now_ms() - started,
        process_state: get_process_state(),
    }
}
