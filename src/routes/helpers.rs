//! Shared helpers for route handlers.

use crate::MorpheusClient;
use axum::http::StatusCode;
use axum::Json;

/// Check that the SDK has a wallet configured.
/// Gateway mode: checked via GATEWAY_REQUIRE_AUTH (set by `pistachio gateway`).
/// Serve mode: wallet must be configured.
pub fn require_wallet(
    client: &MorpheusClient,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    // Gateway mode: auth handled by AccessConfig (API keys / Cloudflare Access).
    // GATEWAY_REQUIRE_AUTH is set automatically by `pistachio gateway`.
    if std::env::var("GATEWAY_REQUIRE_AUTH")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false)
    {
        return Ok(());
    }
    if !client.config.has_wallet() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": {
                    "message": "Staking wallet required. Run: pistachio config set private-key",
                    "type": "authentication_error",
                    "code": "wallet_required"
                }
            })),
        ));
    }
    Ok(())
}
