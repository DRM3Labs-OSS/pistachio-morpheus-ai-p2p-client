use std::sync::LazyLock;
use std::sync::RwLock;
use std::time::Instant;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Alert {
    pub id: String,
    pub severity: AlertSeverity,
    pub title: String,
    pub message: String,
    #[serde(skip)]
    pub created_at: Instant,
    pub age_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

struct StoredAlert {
    id: String,
    severity: AlertSeverity,
    title: String,
    message: String,
    created_at: Instant,
}

static ALERTS: LazyLock<RwLock<Vec<StoredAlert>>> = LazyLock::new(|| RwLock::new(Vec::new()));

pub fn set(id: &str, severity: AlertSeverity, title: &str, message: &str) {
    let mut alerts = ALERTS.write().unwrap();
    if let Some(existing) = alerts.iter_mut().find(|a| a.id == id) {
        existing.severity = severity;
        existing.title = title.to_string();
        existing.message = message.to_string();
        existing.created_at = Instant::now();
    } else {
        alerts.push(StoredAlert {
            id: id.to_string(),
            severity,
            title: title.to_string(),
            message: message.to_string(),
            created_at: Instant::now(),
        });
    }
}

pub fn clear(id: &str) {
    let mut alerts = ALERTS.write().unwrap();
    alerts.retain(|a| a.id != id);
}

pub fn active() -> Vec<Alert> {
    let alerts = ALERTS.read().unwrap();
    alerts
        .iter()
        .map(|a| Alert {
            id: a.id.clone(),
            severity: a.severity,
            title: a.title.clone(),
            message: a.message.clone(),
            created_at: a.created_at,
            age_secs: a.created_at.elapsed().as_secs(),
        })
        .collect()
}
