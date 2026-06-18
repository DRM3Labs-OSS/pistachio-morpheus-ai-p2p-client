use super::types::{ExpiredSession, Session};
use std::collections::HashMap;

pub struct SessionPool {
    pub sessions: HashMap<String, Vec<Session>>,
    pub expired: Vec<ExpiredSession>,
    pub expired_stake: f64,
    total: usize,
    closed_blacklist: std::collections::HashSet<String>,
    close_failures: std::collections::HashMap<String, u32>,
}

const BLACKLIST_FILE: &str = ".closed_sessions.json";

impl SessionPool {
    pub fn new() -> Self {
        let closed_blacklist = Self::load_blacklist();
        if !closed_blacklist.is_empty() {
            tracing::info!(
                "Loaded {} closed session IDs from blacklist",
                closed_blacklist.len()
            );
        }
        Self {
            sessions: HashMap::new(),
            expired: Vec::new(),
            expired_stake: 0.0,
            total: 0,
            closed_blacklist,
            close_failures: std::collections::HashMap::new(),
        }
    }

    pub fn bump_close_failure(&mut self, session_id: &str) -> u32 {
        let entry = self
            .close_failures
            .entry(session_id.to_string())
            .or_insert(0);
        *entry += 1;
        *entry
    }

    pub(crate) fn load_blacklist() -> std::collections::HashSet<String> {
        match std::fs::read_to_string(BLACKLIST_FILE) {
            Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
            Err(_) => std::collections::HashSet::new(),
        }
    }

    pub(crate) fn save_blacklist(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.closed_blacklist) {
            if let Err(e) = std::fs::write(BLACKLIST_FILE, json) {
                tracing::warn!("Failed to save closed sessions blacklist: {}", e);
            }
        }
    }

    pub(crate) fn closed_blacklist(&self) -> &std::collections::HashSet<String> {
        &self.closed_blacklist
    }

    pub(crate) fn closed_blacklist_mut(&mut self) -> &mut std::collections::HashSet<String> {
        &mut self.closed_blacklist
    }

    pub fn add_session(&mut self, session: Session) {
        self.sessions
            .entry(session.model_id.clone())
            .or_default()
            .push(session);
        self.total += 1;
    }

    pub fn rekey_by_marketplace(
        &mut self,
        bid_to_model_id: &std::collections::HashMap<String, String>,
    ) {
        let mut rekeyed = std::collections::HashMap::<String, Vec<Session>>::new();
        let mut count = 0;

        for (_old_key, sessions) in self.sessions.drain() {
            for mut session in sessions {
                if let Some(marketplace_mid) = bid_to_model_id.get(&session.bid_id) {
                    let normalized = marketplace_mid.to_lowercase();
                    if normalized != session.model_id {
                        session.model_id = normalized;
                        count += 1;
                    }
                }
                rekeyed
                    .entry(session.model_id.clone())
                    .or_default()
                    .push(session);
            }
        }

        self.sessions = rekeyed;
        if count > 0 {
            tracing::info!(
                "Re-keyed {} sessions by marketplace bid model_id ({} groups)",
                count,
                self.sessions.len()
            );
        }
    }

    pub fn total(&self) -> usize {
        self.total
    }

    pub fn set_total(&mut self, total: usize) {
        self.total = total;
    }

    pub fn total_stake_mor(&self) -> f64 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.sessions
            .values()
            .flat_map(|v| v.iter())
            .filter(|s| !s.is_expired())
            .filter(|s| s.expires_at > now)
            .map(|s| s.stake_amount.parse::<f64>().unwrap_or(0.0) / 1e18)
            .sum()
    }

    pub fn count_for_model(&self, model_id: &str) -> usize {
        self.sessions.get(model_id).map(|v| v.len()).unwrap_or(0)
    }

    pub fn models(&self) -> Vec<String> {
        self.sessions.keys().cloned().collect()
    }

    pub fn stats_by_model(&self) -> HashMap<String, usize> {
        self.sessions
            .iter()
            .map(|(k, v)| {
                let active_count = v.iter().filter(|s| !s.is_expired()).count();
                (k.clone(), active_count)
            })
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    pub fn get_expired(&self) -> &[ExpiredSession] {
        &self.expired
    }

    pub fn get_expired_stake(&self) -> f64 {
        self.expired_stake
    }

    pub fn expired_session_ids(&self) -> Vec<String> {
        self.expired.iter().map(|s| s.id.clone()).collect()
    }

    pub fn get_available(&mut self, model_id: &str) -> Option<&mut Session> {
        self.sessions.get_mut(model_id).and_then(|sessions| {
            sessions
                .iter_mut()
                .find(|s| !s.in_use && !s.is_expired() && s.is_synced())
        })
    }

    pub fn claim(&mut self, model_id: &str) -> Option<String> {
        if let Some(session) = self.get_available(model_id) {
            session.in_use = true;
            Some(session.id.clone())
        } else {
            None
        }
    }

    pub fn remove_session(&mut self, session_id: &str) {
        for sessions in self.sessions.values_mut() {
            if let Some(pos) = sessions.iter().position(|s| s.id == session_id) {
                sessions.remove(pos);
                self.total = self.total.saturating_sub(1);
                self.closed_blacklist.insert(session_id.to_string());
                self.save_blacklist();
                self.sessions.retain(|_, v| !v.is_empty());
                return;
            }
        }
        self.sessions.retain(|_, v| !v.is_empty());
    }

    pub fn remove_expired(&mut self, session_id: &str) {
        if let Some(pos) = self.expired.iter().position(|e| e.id == session_id) {
            let removed = self.expired.remove(pos);
            self.expired_stake -= removed.stake_mor;
        }
        self.closed_blacklist.insert(session_id.to_string());
        self.save_blacklist();
    }

    pub fn add_to_blacklist(&mut self, session_id: &str) {
        self.suppress_closed_session(session_id);
    }

    pub fn suppress_closed_session(&mut self, session_id: &str) {
        self.closed_blacklist.insert(session_id.to_string());
        self.save_blacklist();
    }

    pub fn release(&mut self, session_id: &str) {
        for sessions in self.sessions.values_mut() {
            for session in sessions.iter_mut() {
                if session.id == session_id {
                    session.in_use = false;
                    return;
                }
            }
        }
    }

    pub fn sessions_needing_renewal(&self, threshold_secs: u64) -> Vec<&Session> {
        self.sessions
            .values()
            .flat_map(|v| v.iter())
            .filter(|s| s.should_renew(threshold_secs))
            .collect()
    }
}

impl Default for SessionPool {
    fn default() -> Self {
        Self::new()
    }
}
