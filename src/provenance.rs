//! Optional DRM3 Ed25519 provenance receipt signing.
//!
//! Enabled by the `provenance` cargo feature (OFF by default). When the feature
//! is off, [`sign_json`] is a clean no-op and no provenance source is required
//! to build.

/// Sign a JSON response with the per-instance Ed25519 signer.
/// Inserts a `_drm3_provenance` field into the response object.
///
/// No-op when the `provenance` feature is disabled, or if the signer is
/// unavailable (graceful degradation).
#[cfg(feature = "provenance")]
pub fn sign_json(action: &str, response: &mut serde_json::Value) {
    let keypair = match crate::signer::get_or_create_signer() {
        Some(kp) => kp,
        None => return,
    };
    let result = drm3_provenance::Receipt::builder(action)
        .inputs(&serde_json::json!({ "action": action }))
        .and_then(|b| b.outputs(response))
        .and_then(|b| {
            b.metadata(&serde_json::json!({
                "_meta": {
                    "protocol": "drm3-provenance-v1",
                    "service": "pistachio",
                    "version": env!("CARGO_PKG_VERSION"),
                }
            }))
        })
        .and_then(|b| b.sign(&keypair));
    match result {
        Ok(receipt) => {
            if let Some(obj) = response.as_object_mut() {
                obj.insert(
                    "_drm3_provenance".into(),
                    serde_json::to_value(&receipt).unwrap_or_default(),
                );
            }
        }
        Err(e) => {
            tracing::debug!("Provenance sign skipped for {}: {}", action, e);
        }
    }
}

/// No-op signing when the `provenance` feature is disabled.
#[cfg(not(feature = "provenance"))]
pub fn sign_json(_action: &str, _response: &mut serde_json::Value) {}
