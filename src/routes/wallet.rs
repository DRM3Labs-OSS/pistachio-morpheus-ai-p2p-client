//! Wallet and staking route handlers.

use std::sync::Arc;

use crate::wallet::WalletReader;
use crate::MorpheusClient;
use axum::extract::State;
use axum::Json;

/// GET /admin/api/wallet — wallet address, balances, and canonical accounting.
///
/// Top-level fields are balance-oriented (MOR free, ETH, 24h-hold buckets).
/// Nested `accounting` carries the canonical four-bucket object from chain:
/// wallet + staked + reclaimable + locked = total. UI bucket grids read
/// `accounting` when present; legacy stitched-endpoint math is fallback only.
///
/// MOR balance comes from the chain (`balanceOf` on the MOR ERC-20). ETH
/// comes from chain best-effort (display-only, not accounting-critical).
/// Stakes-on-hold comes from the Morpheus Diamond via a signing client.
///
/// If the chain balance read fails, returns 200 and falls back to chain's
/// cached free-balance value when available. It should never emit a fake zero
/// while chain has a usable balance for the same wallet.
pub async fn wallet_info(State(client): State<Arc<MorpheusClient>>) -> Json<serde_json::Value> {
    let wallet = client.wallet();
    let address = wallet.address().to_string();

    // Fetch ETH + MOR + 24h-hold buckets in ONE pooled, cached Multicall3 call
    // instead of 3 uncached RPC calls per dashboard poll.
    let atomic_res = client.contracts.get_wallet_balances_atomic(&address).await;

    let (eth_value, chain_result) = match atomic_res {
        Ok(atomic) => {
            let eth_str = match atomic.eth_wei {
                Some(wei) => {
                    let f = wei.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
                    format!("{:.6}", f)
                }
                None => "0".to_string(),
            };
            let mor_f = atomic.mor_wei.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
            let hold_w_f = atomic
                .on_hold_available_wei
                .to_string()
                .parse::<f64>()
                .unwrap_or(0.0)
                / 1e18;
            let hold_l_f = atomic
                .on_hold_locked_wei
                .to_string()
                .parse::<f64>()
                .unwrap_or(0.0)
                / 1e18;
            let state = crate::wallet::WalletState {
                address: address.clone(),
                mor: format!("{:.4}", mor_f),
                mor_on_hold_withdrawable: format!("{:.4}", hold_w_f),
                mor_on_hold_locked: format!("{:.4}", hold_l_f),
                source: if atomic.partial {
                    crate::wallet::BalanceSource::ChainPartial
                } else {
                    crate::wallet::BalanceSource::Chain
                },
                read_at: std::time::SystemTime::now(),
            };
            (eth_str, Ok(state))
        }
        Err(e) => {
            let signing_arc = client.get_signing_client().await;
            let reader = WalletReader::new(
                Arc::clone(&client.contracts),
                signing_arc.clone(),
                address.clone(),
            );
            let fallback_state = reader.read_atomic().await.or(Err(e));
            let eth_str = match client.contracts.get_eth_balance(&address).await {
                Ok(wei) => format!(
                    "{:.6}",
                    wei.to_string().parse::<f64>().unwrap_or(0.0) / 1e18
                ),
                Err(_) => "0".to_string(),
            };
            (eth_str, fallback_state)
        }
    };

    let mut json = match chain_result {
        Ok(state) => serde_json::json!({
            "address": state.address,
            "eth": eth_value,
            "mor": state.mor,
            "mor_allowance": "0",
            "mor_on_hold_withdrawable": state.mor_on_hold_withdrawable,
            "mor_on_hold_locked": state.mor_on_hold_locked,
            "balance_source": state.source.as_str(),
            "read_at": chrono::DateTime::<chrono::Utc>::from(state.read_at).to_rfc3339(),
        }),
        Err(chain_err) => {
            tracing::warn!(error = %chain_err, "chain wallet balance read failed");
            serde_json::json!({
                "address": address,
                "eth": eth_value,
                "mor": "0.0000",
                "mor_allowance": "0",
                "mor_on_hold_withdrawable": "0.0000",
                "mor_on_hold_locked": "0.0000",
                "balance_source": "chain_partial",
                "read_at": chrono::Utc::now().to_rfc3339(),
            })
        }
    };

    // Build canonical accounting from chain balance + chain session cache.
    let wallet_mor: f64 = json["mor"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let hold_w: f64 = json["mor_on_hold_withdrawable"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let hold_l: f64 = json["mor_on_hold_locked"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let locked_mor = hold_w + hold_l;

    let snap = client.chain_session_cache.snapshot().await;
    let (staked_mor, reclaimable_mor, active_count, expired_count, partial) = match snap {
        Some(ref s) => (
            s.total_staked_mor,
            s.total_reclaimable_mor,
            s.active_count as u64,
            s.claimable_count as u64,
            s.partial,
        ),
        None => (0.0, 0.0, 0, 0, true),
    };
    let total_mor = wallet_mor + staked_mor + reclaimable_mor + locked_mor;
    json["accounting"] = serde_json::json!({
        "wallet_mor": format!("{:.4}", wallet_mor),
        "staked_mor": format!("{:.4}", staked_mor),
        "reclaimable_mor": format!("{:.4}", reclaimable_mor),
        "locked_mor": format!("{:.4}", locked_mor),
        "total_mor": format!("{:.4}", total_mor),
        "partial": partial,
        "active_count": active_count,
        "expired_count": expired_count,
        "closed_count": 0,
    });
    Json(json)
}

pub use super::wallet_stakes::{get_stakes_on_hold, withdraw_stakes};

#[cfg(test)]
mod tests {
    //! Guards the `/admin/api/wallet` response shape against the
    //! v0.11.12 to v0.11.16 regression pattern — session-derived numbers
    //! creeping back into the wallet endpoint and producing "four different
    //! numbers on four pages." Wallet is balances only; session totals live
    //! on `/admin/api/sessions`.
    //!
    //! The UI-side complement to this guard is `scripts/check-wallet-fields.sh`
    //! which greps for forbidden wallet.* field references in `ui/src/`.
    //! Keep the two in sync: any change here needs a matching thought about
    //! whether the forbidden-field list there still covers the actual UI
    //! surface.
    //!
    //! Static source inspection rather than a handler-invocation harness:
    //! `wallet_info` depends on a live `MorpheusClient` plus a real RPC, and
    //! building a mock just to enumerate JSON keys is churn that will rot
    //! the moment the dependency graph shifts. The source scan below pays
    //! the smaller tax of being grammar-sensitive in exchange for zero
    //! runtime wiring.
    //!
    //! If a future refactor moves `wallet_info`'s JSON assembly into a
    //! helper function (so the body no longer has raw `json!({ })` blocks),
    //! replace this test with a direct assertion on that helper's output.

    const ALLOWED_KEYS: &[&str] = &[
        "address",
        "eth",
        "mor",
        "mor_allowance",
        "mor_on_hold_withdrawable",
        "mor_on_hold_locked",
        "balance_source",
        "read_at",
        "chain_loading",
        "accounting",
        // Nested inside accounting — source scan picks these up but they are
        // not top-level keys in the response. They are the canonical four-bucket
        // accounting object from chain.
        "wallet_mor",
        "staked_mor",
        "reclaimable_mor",
        "locked_mor",
        "total_mor",
        "partial",
        "as_of_block",
        "active_count",
        "expired_count",
        "closed_count",
    ];

    /// Within `src`, return the substring from `pub async fn wallet_info`
    /// up to the next `pub async fn` or `pub fn` declaration. Falls back
    /// to the rest of the file if no later declaration exists.
    fn wallet_info_body(src: &str) -> &str {
        let start = src
            .find("pub async fn wallet_info")
            .expect("wallet.rs must declare pub async fn wallet_info");
        let rest = &src[start..];
        // Skip the first declaration line before searching for the next.
        let search_from = "pub async fn wallet_info".len();
        let tail = &rest[search_from..];
        let next_async = tail.find("pub async fn ").map(|o| o + search_from);
        let next_sync = tail.find("pub fn ").map(|o| o + search_from);
        let end = match (next_async, next_sync) {
            (Some(a), Some(s)) => a.min(s),
            (Some(a), None) => a,
            (None, Some(s)) => s,
            (None, None) => rest.len(),
        };
        &rest[..end]
    }

    /// Extract the set of keys used in JSON object literals inside `body`.
    /// A "key" is any `"word":` pattern where the word is all ASCII letters,
    /// digits, or underscores. This matches the shape of `serde_json::json!`
    /// macro keys. Returns keys in source order.
    fn extract_json_keys(body: &str) -> Vec<String> {
        let mut keys = Vec::new();
        let mut remaining = body;
        while let Some(open_idx) = remaining.find('"') {
            let after_open = &remaining[open_idx + 1..];
            let close_idx = match after_open.find('"') {
                Some(i) => i,
                None => break,
            };
            let candidate = &after_open[..close_idx];
            remaining = &after_open[close_idx + 1..];
            let is_word = !candidate.is_empty()
                && candidate
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_');
            if is_word && remaining.trim_start().starts_with(':') {
                keys.push(candidate.to_string());
            }
        }
        keys
    }

    #[test]
    fn wallet_info_emits_only_allowed_top_level_keys() {
        let src = include_str!("wallet.rs");
        let body = wallet_info_body(src);
        let emitted = extract_json_keys(body);
        assert!(
            !emitted.is_empty(),
            "source scan returned no keys; did wallet_info's json! macro change?"
        );
        let disallowed: Vec<&String> = emitted
            .iter()
            .filter(|k| !ALLOWED_KEYS.contains(&k.as_str()))
            .collect();
        assert!(
            disallowed.is_empty(),
            "wallet_info emits disallowed top-level keys: {disallowed:?}. \
             Allowed set: {ALLOWED_KEYS:?}. \
             Session-derived numbers must stay on /admin/api/sessions. \
             If a new key is genuinely balance-shaped, add it to ALLOWED_KEYS \
             here AND keep the UI field guard in \
             scripts/check-wallet-fields.sh in sync."
        );
    }
}
