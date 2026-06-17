//! Pasteable markdown diagnostic report.
//!
//! When chain is stuck and a user asks an agent "what is wrong", we want
//! one URL that emits everything an agent needs in one copy-paste: Pistachio
//! version, chain URL and sync state, every pending chain_write with age,
//! local time. See docs/knowledge/drm3-platform/chain.md.

use std::fmt::Write;
use std::sync::Arc;

use axum::extract::State;
use axum::{Extension, Json};

use crate::chain_writes::ChainWriteStore;
use crate::MorpheusClient;

/// GET /admin/api/diagnostic-report
///
/// Returns `{ markdown: "..." }`. The UI's copy button drops `markdown`
/// straight on the clipboard.
pub async fn diagnostic_report(
    State(client): State<Arc<MorpheusClient>>,
    Extension(writes): Extension<Arc<ChainWriteStore>>,
) -> Json<serde_json::Value> {
    let wallet = client.config.wallet_address.as_deref().unwrap_or("");
    let cache_url = &client.config.cache_url;

    let now = chrono::Utc::now();
    let version = env!("CARGO_PKG_VERSION");

    let chain = client.wallet_cache.get().await;
    let chain_reachable = chain.is_some();
    let synced_block = chain.as_ref().map(|d| d.synced_block).unwrap_or(0);
    let blocks_behind = chain.as_ref().map(|d| d.blocks_behind).unwrap_or(0);

    let recent = writes.list_recent(wallet, 50).unwrap_or_default();
    let pending: Vec<_> = recent
        .iter()
        .filter(|w| w.chain_reflected_at.is_none())
        .collect();
    let stuck_15m = writes.count_stuck(900).unwrap_or(0);
    let stuck_1h = writes.count_stuck(3600).unwrap_or(0);
    let stuck_24h = writes.count_stuck(86400).unwrap_or(0);

    let oldest_pending_age = pending
        .iter()
        .filter_map(|w| parse_sql_datetime(&w.created_at))
        .map(|t| now - t)
        .max();

    let mut md = String::new();
    let _ = writeln!(
        md,
        "# Pistachio diagnostic, {}",
        now.format("%Y-%m-%d %H:%M UTC")
    );
    let _ = writeln!(md);
    let _ = writeln!(md, "Pistachio: v{version}");
    let _ = writeln!(md, "Wallet: {}", short(wallet));
    let _ = writeln!(md, "chain: {cache_url}");
    let _ = writeln!(md, "chain reachable: {chain_reachable}");
    let _ = writeln!(md, "chain synced block: {synced_block}");
    let _ = writeln!(md, "chain blocks behind: {blocks_behind}");
    let _ = writeln!(md);
    let _ = writeln!(md, "Chain writes tracked: {}", recent.len());
    let _ = writeln!(md, "  Pending chain reflection: {}", pending.len());
    if let Some(age) = oldest_pending_age {
        let _ = writeln!(md, "  Oldest pending: {}", fmt_duration(age));
    }
    let _ = writeln!(md, "  Stuck over 15m: {stuck_15m}");
    let _ = writeln!(md, "  Stuck over 1h: {stuck_1h}");
    let _ = writeln!(md, "  Stuck over 24h: {stuck_24h}");
    let _ = writeln!(md);

    if !pending.is_empty() {
        let _ = writeln!(md, "## Pending writes");
        for w in &pending {
            let age = parse_sql_datetime(&w.created_at)
                .map(|t| now - t)
                .map(fmt_duration)
                .unwrap_or_else(|| "?".into());
            let last_checked = w
                .chain_last_checked_at
                .as_deref()
                .and_then(parse_sql_datetime)
                .map(|t| now - t)
                .map(fmt_duration)
                .unwrap_or_else(|| "never".into());
            let sid = w.session_id.as_deref().map(short).unwrap_or_default();
            let tx = short(&w.tx_hash);
            let _ = writeln!(
                md,
                "- {kind} session {sid} tx {tx}",
                kind = w.kind,
                sid = sid,
                tx = tx,
            );
            let _ = writeln!(
                md,
                "  created {age} ago, chain last checked {last_checked} ago."
            );
            if let Some(payload) = &w.payload {
                let _ = writeln!(md, "  payload: {}", payload);
            }
        }
        let _ = writeln!(md);
    }

    let _ = writeln!(md, "## Interpretation hint");
    if blocks_behind > 10 {
        let _ = writeln!(
            md,
            "chain reports {blocks_behind} blocks behind. Likely sync is lagging, not broken."
        );
    } else if stuck_15m > 0 && blocks_behind <= 3 {
        let _ = writeln!(
            md,
            "chain reports it is caught up (blocksBehind={blocks_behind}) but {stuck_15m} write(s) have been unreflected over 15 minutes. Suspect chain architectural issue, not indexing lag. Escalate upstream."
        );
    } else if stuck_1h > 0 {
        let _ = writeln!(
            md,
            "Multiple writes stuck over 1 hour. chain triage required."
        );
    } else if pending.is_empty() {
        let _ = writeln!(md, "No pending writes. Pistachio and chain agree.");
    } else {
        let _ = writeln!(md, "Writes pending but within normal settle window. Expect them to resolve on the next reconciler tick.");
    }

    Json(serde_json::json!({
        "markdown": md,
        "generated_at": now.to_rfc3339(),
        "pistachio_version": version,
        "chain": {
            "reachable": chain_reachable,
            "url": cache_url,
            "synced_block": synced_block,
            "blocks_behind": blocks_behind,
        },
        "chainWritesPending": pending.len(),
        "stuck15m": stuck_15m,
        "stuck1h": stuck_1h,
        "stuck24h": stuck_24h,
    }))
}

fn short(hex: &str) -> String {
    if hex.len() > 14 {
        format!("{}…{}", &hex[..8], &hex[hex.len() - 4..])
    } else {
        hex.to_string()
    }
}

fn fmt_duration(d: chrono::Duration) -> String {
    let secs = d.num_seconds().max(0);
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else if secs < 86400 {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}d {}h", secs / 86400, (secs % 86400) / 3600)
    }
}

fn parse_sql_datetime(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let dt = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok()?;
    Some(dt.and_utc())
}
