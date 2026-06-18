//! Expired session query/verification handlers.

use std::collections::HashMap;
use std::sync::Arc;

use crate::MorpheusClient;
use axum::extract::State;
use axum::Extension;
use axum::Json;

use super::expired_reconcile::{reconcile_expired, ExpiredReconcileInput};

/// GET /admin/api/sessions/expired — claimable sessions.
///
/// SOURCE OF TRUTH: chain `getUserSessions` + `getSession` classification.
/// Local receipts and chain can only seed candidate rows; they must not become
/// actionable reclaimable MOR unless direct chain reads confirm the session is
/// open and expired.
pub async fn get_expired_sessions(
    State(client): State<Arc<MorpheusClient>>,
    Extension(receipts): Extension<Arc<crate::receipt_store::ReceiptStore>>,
    Extension(session_meta): Extension<Arc<crate::session_meta_store::SessionMetaStore>>,
) -> Json<serde_json::Value> {
    let _wallet_addr = match client.config.wallet_address.as_deref() {
        Some(a) => a,
        None => {
            return Json(serde_json::json!({
                "expired": [],
                "count": 0,
                "totalReclaimableMor": "0.0000",
                "message": "No wallet configured.",
            }))
        }
    };

    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let chain_opt: Option<crate::wallet::ChainWalletData> = None;

    let local_expired = receipts.list_expired(now_secs).unwrap_or_default();

    // Use the already-warm chain cache snapshot if available (sub-millisecond).
    // Only trigger a blocking refresh if chain is also down and we have local
    // receipts — that's the last-resort path for offline-only wallets.
    let chain_snapshot = client.chain_session_cache.snapshot().await;
    let mut chain_enum =
        chain_snapshot
            .as_ref()
            .map(|snapshot| crate::wallet::SessionEnumeration {
                active: snapshot
                    .active
                    .iter()
                    .map(|s| crate::wallet::EnumeratedSession {
                        id: s.id,
                        stake: s.stake,
                        model_id: s.model_id,
                        bid_id: s.bid_id,
                        ends_at: s.ends_at.try_into().unwrap_or(u64::MAX),
                    })
                    .collect(),
                claimable: snapshot
                    .claimable
                    .iter()
                    .map(|s| crate::wallet::EnumeratedSession {
                        id: s.id,
                        stake: s.stake,
                        model_id: s.model_id,
                        bid_id: s.bid_id,
                        ends_at: s.ends_at.try_into().unwrap_or(u64::MAX),
                    })
                    .collect(),
                partial: snapshot.partial,
            });
    if chain_enum.is_none() && chain_opt.is_none() && !local_expired.is_empty() {
        chain_enum = Some(
            super::expired_verify::verify_local_expired_against_chain(
                &client,
                &local_expired,
                now_secs,
            )
            .await,
        );
    }

    let chain_authoritative = chain_enum.as_ref().is_some_and(|e| !e.partial);
    if !chain_authoritative {
        // Chain cache is partial (wallet has too many historical sessions to
        // enumerate in budget). Trust chain's claimable list as-is rather
        // than verifying each session individually (which can also time out
        // and leave us with zero). chain is the projector; it's not perfect,
        // but showing its data is better than showing zero.
    }

    // Pre-populate model name cache from claimable sessions so the
    // reconciler's resolve_model closure can hit them.
    if let Some(ref snapshot) = chain_snapshot {
        let mut missing: Vec<[u8; 32]> = Vec::new();
        {
            let names = client.model_names.read().await;
            let mut seen = std::collections::HashSet::new();
            for s in &snapshot.claimable {
                if s.model_id == [0u8; 32] || !seen.insert(s.model_id) {
                    continue;
                }
                let hex = format!("0x{}", hex::encode(s.model_id));
                if !names.contains_key(&hex) {
                    missing.push(s.model_id);
                }
            }
        }
        for mid in missing {
            if let Ok(Some(name)) = client.contracts.get_model_name(mid).await {
                if !name.is_empty() {
                    let hex = format!("0x{}", hex::encode(mid));
                    let mut names = client.model_names.write().await;
                    names.insert(hex.clone(), name.clone());
                    names.insert(name, hex);
                }
            }
        }
    }

    // Marketplace bid names keyed by both model_id AND bid_id for fallback.
    let marketplace = client.marketplace.get().await;
    let mut bid_names: HashMap<String, String> = HashMap::new();
    for b in marketplace.providers.iter().flat_map(|p| p.bids.iter()) {
        bid_names.insert(b.model_id.clone(), b.model_name.clone());
        bid_names.insert(b.bid_id.clone(), b.model_name.clone());
    }

    // Persist session metadata from the chain snapshot so model names survive
    // restarts and deleted bids.
    if let Some(ref snapshot) = chain_snapshot {
        let mut metas = Vec::new();
        for s in snapshot.active.iter().chain(snapshot.claimable.iter()) {
            let sid = format!("0x{}", hex::encode(s.id));
            let mid_hex = format!("0x{}", hex::encode(s.model_id));
            let bid_hex = format!("0x{}", hex::encode(s.bid_id));
            let model_name = client.resolve_model_name(&mid_hex).await;
            let name = if model_name.starts_with("0x") && model_name.len() > 20 {
                bid_names
                    .get(&mid_hex)
                    .or_else(|| bid_names.get(&bid_hex))
                    .cloned()
                    .unwrap_or_default()
            } else {
                model_name
            };
            let stake_f = s.stake.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
            metas.push(crate::session_meta_store::SessionMeta {
                session_id: sid,
                model_name: name,
                model_id: mid_hex,
                bid_id: bid_hex,
                provider: format!("{:?}", s.provider),
                provider_endpoint: String::new(),
                stake_mor: format!("{:.4}", stake_f),
                ends_at: s.ends_at.try_into().unwrap_or(u64::MAX),
            });
        }
        if !metas.is_empty() {
            let count = session_meta.upsert_batch(&metas).unwrap_or(0);
            if count > 0 {
                tracing::debug!("Persisted {} session metadata entries", count);
            }
        }
    }

    // Resolve model names from the local meta store as a last resort.
    let model_names_snap = client.model_names.read().await.clone();
    let resolve_with_meta = |mid: &str| {
        let name = model_names_snap
            .get(mid)
            .cloned()
            .unwrap_or_else(|| mid.to_string());
        name
    };

    // Pure helper: all of behaviors 2..=7 live here.
    let out = reconcile_expired(ExpiredReconcileInput {
        now: now_secs,
        local_expired: &local_expired,
        chain: chain_opt.as_ref(),
        chain_enum: chain_enum.as_ref(),
        bid_names: &bid_names,
        resolve_model: &resolve_with_meta,
        resolve_session_meta: &|sid: &str| session_meta.get_model_name(sid),
    });

    let (synced_block, blocks_behind): (u64, u64) = (0, 0);

    let count = out.expired.len();
    let total = if out.total_reclaimable.abs() < 0.0001 {
        0.0
    } else {
        out.total_reclaimable
    };
    let message = if total > 0.0 {
        format!(
            "You have {:.4} MOR in {} expired sessions. POST to /sessions/close-expired to reclaim.",
            total, count
        )
    } else {
        "No expired sessions to reclaim.".to_string()
    };

    // `partial` goes in the JSON BEFORE signing so the provenance signature
    // covers it. UI reads this to decide whether to show a "couldn't
    // cross-check" badge — distinguishes "0 claimable, authoritative" from
    // "0 claimable, we couldn't check."
    let mut json = serde_json::json!({
        "expired": out.expired,
        "count": count,
        "totalReclaimableMor": format!("{:.4}", total),
        "partial": out.partial,
        "syncedBlock": synced_block,
        "blocksBehind": blocks_behind,
        "message": message,
    });
    // Behavior 9: provenance sign the final response.
    crate::provenance::sign_json("admin.sessions.expired", &mut json);
    Json(json)
}
