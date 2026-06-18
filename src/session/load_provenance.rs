//! Provenance receipt verification for cache session payloads. The verification
//! is gated behind the `provenance` feature (off by default); with it off this
//! is a no-op. Split out of `load.rs` to keep the cfg-gated blocks isolated.

/// Verifies any `_provenance` / `_provenance_aggregate` receipts embedded in the
/// raw cache JSON. No-op unless the `provenance` feature is enabled.
pub(super) fn verify_session_provenance(raw_json: &serde_json::Value) {
    #[cfg(not(feature = "provenance"))]
    let _ = raw_json;

    #[cfg(feature = "provenance")]
    if let Some(provenance) = raw_json.get("_provenance") {
        if provenance.get("receipt_count").is_some() || provenance.get("merkle_root").is_some() {
            if let Some(rc) = provenance.get("receipt_count").and_then(|v| v.as_u64()) {
                tracing::info!(
                    receipt_count = rc,
                    merkle_root = %provenance.get("merkle_root").and_then(|v| v.as_str()).unwrap_or(""),
                    "chain session row-level provenance detected"
                );
            }
        } else {
            match serde_json::from_value::<drm3_provenance::Receipt>(provenance.clone()) {
                Ok(receipt) => match receipt.verify() {
                    Ok(()) => {
                        tracing::info!(
                            receipt_id = %receipt.id,
                            action = %receipt.action,
                            "chain session provenance verified"
                        );
                    }
                    Err(e) => {
                        tracing::warn!(
                            receipt_id = %receipt.id,
                            error = %e,
                            "chain session provenance verification FAILED"
                        );
                    }
                },
                Err(e) => {
                    tracing::debug!("Could not parse session provenance receipt: {}", e);
                }
            }
        }
    }

    #[cfg(feature = "provenance")]
    if let Some(agg) = raw_json.get("_provenance_aggregate") {
        match serde_json::from_value::<drm3_provenance::Receipt>(agg.clone()) {
            Ok(receipt) => match receipt.verify() {
                Ok(()) => {
                    tracing::info!(
                        receipt_id = %receipt.id,
                        action = %receipt.action,
                        "chain session aggregate provenance verified"
                    );
                }
                Err(e) => {
                    tracing::warn!(
                        receipt_id = %receipt.id,
                        error = %e,
                        "chain session aggregate provenance verification FAILED"
                    );
                }
            },
            Err(e) => {
                tracing::debug!("Could not parse session aggregate provenance: {}", e);
            }
        }
    }
}
