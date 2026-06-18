//! Access control: identity extraction, role resolution, and audit logging.
//!
//! Auth happens at the edge (Cloudflare Access) or via API keys.
//! The SDK reads identity from headers and resolves roles from config.
//!
//! Two planes:
//! - **Admin**: Full access (sessions, wallet, plans, marketplace, logs)
//! - **Inference**: Chat completions, models, health only

mod errors;
mod extractors;
mod types;

pub use errors::{
    openai_bad_request, openai_internal_error, sdk_error_to_response, sdk_error_to_status,
};
pub use extractors::{AdminOnly, Authenticated};
pub use types::{AccessConfig, ApiKeyConfig, AuthSource, Identity, Role};

use axum::Json;

/// Log an authenticated request for audit trail.
pub fn audit_log(identity: &Identity, method: &str, path: &str, extra: &str) {
    tracing::info!(
        "[{}] {} {} {} {}",
        identity.role,
        identity.name,
        method,
        path,
        extra
    );
}

/// GET /api/auth/me — return current identity (for UI role detection).
pub async fn auth_me(auth: Authenticated) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "name": auth.0.name,
        "role": auth.0.role,
        "source": auth.0.source,
    }))
}
