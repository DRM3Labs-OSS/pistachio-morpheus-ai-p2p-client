//! Axum extractors for authenticated and admin-only identities.

use axum::{
    extract::FromRequestParts,
    http::request::Parts,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

use super::errors::{openai_auth_error, openai_permission_error};
use super::types::{AccessConfig, AuthSource, Identity, Role};

/// Resolve identity checking both env-var keys AND the embedded SQLite keystore.
fn resolve_with_extensions(parts: &Parts) -> Option<Identity> {
    let config = parts
        .extensions
        .get::<Arc<AccessConfig>>()
        .cloned()
        .unwrap_or_else(|| Arc::new(AccessConfig::default()));

    // Try env-var keys + CF Access first
    if let Some(identity) = config.resolve(&parts.headers) {
        return Some(identity);
    }

    // Try embedded keystore (pst_... keys from ~/.pistachio/keys.db)
    #[cfg(feature = "cli")]
    {
        if let Some(keystore) = parts.extensions.get::<Arc<crate::keystore::KeyStore>>() {
            if let Some(bearer) = AccessConfig::extract_bearer(&parts.headers) {
                if bearer.starts_with("pst_") {
                    if let Ok(Some(record)) = keystore.validate_key(&bearer) {
                        // Check rate limits
                        if let Ok(false) = keystore.check_rate_limit(
                            &record.id,
                            record.rate_limit_rpm,
                            record.rate_limit_rpd,
                        ) {
                            return None; // Rate limited — treated as auth failure
                        }

                        let role = match record.role.as_str() {
                            "admin" => Role::Admin,
                            _ => Role::Inference,
                        };

                        // Parse allowed_models JSON array
                        let allowed_models = record
                            .allowed_models
                            .as_ref()
                            .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok());

                        return Some(Identity {
                            name: record.name,
                            role,
                            source: AuthSource::ApiKey,
                            key_id: Some(record.id),
                            allowed_models,
                            max_tokens_per_request: record.max_tokens_per_request,
                            lane_quota: record.lane_quota,
                        });
                    }
                }
            }
        }
    }

    None
}

/// Axum extractor for authenticated identity (any role).
///
/// Checks env-var keys, Cloudflare Access, and embedded keystore.
/// Returns 401 if unauthenticated.
#[derive(Debug, Clone)]
pub struct Authenticated(pub Identity);

#[axum::async_trait]
impl<S: Send + Sync> FromRequestParts<S> for Authenticated {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        match resolve_with_extensions(parts) {
            Some(identity) => Ok(Authenticated(identity)),
            // User-facing message: neutral, no implementation hints. The status
            // (401) and error code (`unauthorized` in the body) are still
            // diagnosable by clients/scripts, but the human-readable message
            // doesn't leak that we use Bearer keys, doesn't blame the user,
            // and doesn't change shape if the backend is misconfigured vs the
            // user's session simply expired.
            None => Err(
                openai_auth_error("Access denied. Sign in or check back later.").into_response(),
            ),
        }
    }
}

/// Axum extractor for admin-only identity.
///
/// Returns 401 if unauthenticated, 403 if wrong role.
#[derive(Debug, Clone)]
pub struct AdminOnly(pub Identity);

#[axum::async_trait]
impl<S: Send + Sync> FromRequestParts<S> for AdminOnly {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        match resolve_with_extensions(parts) {
            Some(identity) if identity.role == Role::Admin => Ok(AdminOnly(identity)),
            // 403 — authenticated but lacks admin role. Same neutral copy
            // discipline: don't reveal RBAC details to anonymous probers.
            Some(_) => Err(openai_permission_error(
                "Access denied. This action is not available on your account.",
            )
            .into_response()),
            None => Err(
                openai_auth_error("Access denied. Sign in or check back later.").into_response(),
            ),
        }
    }
}
