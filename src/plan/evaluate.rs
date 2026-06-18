use super::manager::PlanManager;
use super::tick::{SessionDetail, SessionInfo};
use super::types::*;
use crate::model::strip_capability_suffix;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

pub(crate) fn build_session_map(
    session_list: &[serde_json::Value],
    model_name_aliases: &HashMap<String, Vec<String>>,
) -> HashMap<String, SessionInfo> {
    let mut session_map: HashMap<String, SessionInfo> = HashMap::new();
    for entry in session_list {
        let model = entry["model"].as_str().unwrap_or_default().to_lowercase();
        let model_id = entry["modelId"].as_str().unwrap_or_default().to_string();
        let status = entry["status"].as_str().unwrap_or("available");
        let count = if status == "expired" {
            0u32
        } else {
            entry["sessions"].as_u64().unwrap_or(0) as u32
        };
        let earliest = entry["expiresAt"].as_u64().unwrap_or(0);
        let total_stake: f64 = entry["totalStakeMor"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0.0);
        let session_details: Vec<SessionDetail> = entry["sessionDetails"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|d| SessionDetail {
                        _session_id: d["sessionId"].as_str().unwrap_or_default().to_string(),
                        expires_at: d["expiresAt"].as_u64().unwrap_or(0),
                        _stake_mor: d["stakeMor"].as_str().unwrap_or("0").parse().unwrap_or(0.0),
                    })
                    .collect()
            })
            .unwrap_or_default();

        let info = SessionInfo {
            _model_id: model_id,
            count,
            earliest_expiry: earliest,
            total_stake_mor: total_stake,
            details: session_details,
        };

        let mid = entry["modelId"].as_str().unwrap_or_default().to_lowercase();
        if !mid.is_empty() && mid != model {
            session_map.entry(mid).or_insert_with(|| info.clone());
        }
        if let Some(aliases) = model_name_aliases.get(&model) {
            for alias in aliases {
                session_map
                    .entry(alias.clone())
                    .or_insert_with(|| info.clone());
            }
        }
        session_map.insert(model.clone(), info);
    }
    session_map
}

pub(crate) async fn evaluate_targets(
    plan_targets: &[PlanModelTarget],
    plan_mode: &AllocationMode,
    session_map: &HashMap<String, SessionInfo>,
    wallet_mor: f64,
    total_mor: f64,
    manager: &Arc<RwLock<PlanManager>>,
) -> (
    Vec<ModelPlanStatus>,
    Vec<(PlanModelTarget, i32)>,
    Vec<(PlanModelTarget, SessionInfo)>,
) {
    let mut statuses: Vec<ModelPlanStatus> = Vec::new();
    let mut models_under: Vec<(PlanModelTarget, i32)> = Vec::new();
    let mut models_over: Vec<(PlanModelTarget, SessionInfo)> = Vec::new();

    for target in plan_targets {
        let key = target.model_id.to_lowercase();
        let display_key = target.display_name.to_lowercase();
        let base_key = strip_capability_suffix(&key).to_lowercase();
        let info = session_map
            .get(&key)
            .or_else(|| session_map.get(&display_key))
            .or_else(|| {
                if base_key != key {
                    session_map.get(&base_key)
                } else {
                    None
                }
            });

        let (effective_target, budget_mor, computed_target): (u32, Option<f64>, Option<u32>);
        match plan_mode {
            AllocationMode::Fixed => {
                effective_target = target.target_sessions;
                budget_mor = None;
                computed_target = None;
            }
            AllocationMode::Percentage => {
                let percent = target.allocation_percent.unwrap_or(0.0);
                let model_budget = total_mor * (percent / 100.0);
                let raw_target = (model_budget / target.mor_per_session).floor() as u32;
                let min_sessions = target.min_sessions.unwrap_or(1);
                let max_affordable = if target.mor_per_session > 0.0 {
                    (wallet_mor / target.mor_per_session).floor() as u32
                } else {
                    0
                };
                effective_target = if raw_target == 0 && wallet_mor >= target.mor_per_session {
                    min_sessions.min(max_affordable)
                } else {
                    raw_target
                };
                budget_mor = Some(model_budget);
                computed_target = Some(effective_target);
            }
        }

        let actual = info.map(|i| i.count).unwrap_or(0);
        let delta = effective_target as i32 - actual as i32;
        let mor_committed = info.map(|i| i.total_stake_mor).unwrap_or(0.0);
        let mor_needed = if delta > 0 {
            delta as f64 * target.mor_per_session
        } else {
            0.0
        };
        let earliest = info.and_then(|i| {
            if i.earliest_expiry > 0 {
                Some(i.earliest_expiry)
            } else {
                None
            }
        });

        let backed_off;
        let fail_count;
        {
            let mgr = manager.read().await;
            backed_off = mgr.is_backed_off(&target.model_id);
            fail_count = mgr.failure_count(&target.model_id);
        }

        let next_action = if backed_off {
            Some("backoff".into())
        } else if delta > 0 {
            Some(format!("create {} session(s)", delta))
        } else if delta < 0 {
            Some(format!("letting {} excess session(s) expire", -delta))
        } else {
            None
        };

        let max_affordable = if target.mor_per_session > 0.0 {
            Some((wallet_mor / target.mor_per_session).floor() as u32)
        } else {
            None
        };

        statuses.push(ModelPlanStatus {
            model_id: target.model_id.clone(),
            display_name: target.display_name.clone(),
            priority: target.priority,
            target_sessions: effective_target,
            actual_sessions: actual,
            delta,
            mor_committed,
            mor_per_session: target.mor_per_session,
            mor_needed,
            earliest_expiry: earliest,
            next_action,
            failure_count: fail_count,
            paused: backed_off,
            allocation_mode: Some(match plan_mode {
                AllocationMode::Fixed => "fixed".into(),
                AllocationMode::Percentage => "percentage".into(),
            }),
            allocation_percent: target.allocation_percent,
            computed_target,
            budget_mor,
            min_sessions: target.min_sessions,
            max_affordable,
            provider: target.provider.clone(),
            provider_endpoint: target.provider_endpoint.clone(),
        });

        let target_with_effective = PlanModelTarget {
            target_sessions: effective_target,
            ..target.clone()
        };

        if delta > 0 && !backed_off {
            models_under.push((target_with_effective, delta));
        } else if delta < 0 {
            if let Some(si) = info {
                models_over.push((target_with_effective, si.clone()));
            }
        }
    }

    models_under.sort_by(|(a, da), (b, db)| db.cmp(da).then(a.priority.cmp(&b.priority)));

    (statuses, models_under, models_over)
}
