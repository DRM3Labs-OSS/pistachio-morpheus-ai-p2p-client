use super::pool::SessionPool;
use super::types::{Session, SessionSource};
use std::collections::HashMap;

impl SessionPool {
    pub fn merge_from(&mut self, new_pool: SessionPool) {
        let local_sessions: HashMap<String, Session> = self
            .sessions
            .values()
            .flat_map(|v| v.iter())
            .filter(|s| s.source == SessionSource::Local)
            .map(|s| (s.id.clone(), s.clone()))
            .collect();

        let in_use_ids: std::collections::HashSet<String> = self
            .sessions
            .values()
            .flat_map(|v| v.iter())
            .filter(|s| s.in_use)
            .map(|s| s.id.clone())
            .collect();

        let new_ids: std::collections::HashSet<String> = new_pool
            .sessions
            .values()
            .flat_map(|v| v.iter())
            .map(|s| s.id.clone())
            .collect();

        let blacklist_snapshot = self.closed_blacklist().clone();

        if blacklist_snapshot.is_empty() {
            let new_total = new_pool.total();
            let new_expired = new_pool.expired;
            let new_expired_stake = new_pool.expired_stake;
            self.sessions = new_pool.sessions;
            restore_in_use(&mut self.sessions, &in_use_ids);
            self.set_total(new_total);
            self.expired = new_expired;
            self.expired_stake = new_expired_stake;
        } else {
            let unfiltered_ids: std::collections::HashSet<String> = new_pool
                .sessions
                .values()
                .flat_map(|v| v.iter())
                .map(|s| s.id.clone())
                .chain(new_pool.expired.iter().map(|e| e.id.clone()))
                .collect();

            let mut filtered_active = 0usize;
            self.sessions = new_pool.sessions;
            restore_in_use(&mut self.sessions, &in_use_ids);
            for sessions in self.sessions.values_mut() {
                let before = sessions.len();
                sessions.retain(|s| !blacklist_snapshot.contains(&s.id));
                filtered_active += before - sessions.len();
            }
            self.sessions.retain(|_, v| !v.is_empty());
            self.set_total(self.sessions.values().map(|v| v.len()).sum());
            if filtered_active > 0 {
                tracing::info!(
                    "Blocked {} closed sessions from reappearing in active pool",
                    filtered_active
                );
            }

            self.expired = new_pool
                .expired
                .into_iter()
                .filter(|e| !blacklist_snapshot.contains(&e.id))
                .collect();
            self.expired_stake = self.expired.iter().map(|e| e.stake_mor).sum();

            let synced: Vec<String> = blacklist_snapshot
                .iter()
                .filter(|id| !unfiltered_ids.contains(*id))
                .cloned()
                .collect();
            if !synced.is_empty() {
                tracing::info!(
                    "Chain synced {} closed sessions, removing from blacklist",
                    synced.len()
                );
                for id in &synced {
                    self.closed_blacklist_mut().remove(id);
                }
                self.save_blacklist();
            }
        }

        let mut preserved = 0;
        let mut upgraded = 0;
        for (id, mut local_session) in local_sessions {
            for sessions in self.sessions.values_mut() {
                sessions.retain(|s| s.id != id);
            }
            self.sessions.retain(|_, v| !v.is_empty());

            if new_ids.contains(&id) {
                local_session.source = SessionSource::Cached;
                upgraded += 1;
            } else {
                preserved += 1;
            }
            self.add_session(local_session);
        }
        self.set_total(self.sessions.values().map(|v| v.len()).sum());

        if preserved > 0 || upgraded > 0 {
            tracing::info!(
                "Session merge: {} local preserved (pending sync), {} upgraded to cached",
                preserved,
                upgraded
            );
        }
    }
}

fn restore_in_use(
    sessions: &mut HashMap<String, Vec<Session>>,
    in_use_ids: &std::collections::HashSet<String>,
) {
    if in_use_ids.is_empty() {
        return;
    }
    let mut restored = 0;
    for bucket in sessions.values_mut() {
        for s in bucket.iter_mut() {
            if in_use_ids.contains(&s.id) {
                s.in_use = true;
                restored += 1;
            }
        }
    }
    if restored > 0 {
        tracing::debug!(
            "Preserved in_use flag on {} active sessions across merge",
            restored
        );
    }
}
