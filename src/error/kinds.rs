//! Named constructors for common SDK and provider errors.

use super::Error;

impl Error {
    // =========================================================================
    // Common SDK errors
    // =========================================================================

    /// No open lane for model.
    pub fn no_open_lane(
        model: &str,
        active: usize,
        max: usize,
        available_models: Vec<String>,
    ) -> Self {
        let message = if max == 0 {
            format!("No lanes configured for '{}'", model)
        } else {
            format!("All lanes for '{}' in use ({}/{})", model, active, max)
        };

        let mut suggestion = String::new();
        if !available_models.is_empty() {
            let models: Vec<&str> = available_models
                .iter()
                .take(5)
                .map(|s| s.as_str())
                .collect();
            suggestion = format!(". Try: {}", models.join(", "));
            if available_models.len() > 5 {
                suggestion.push_str("...");
            }
        }

        Self::sdk("no_open_lane", format!("{}{}", message, suggestion))
            .with_model(model.to_string())
            .with_retry_after(1000)
            .with_context(serde_json::json!({
                "active": active,
                "max": max,
                "available_models": available_models,
            }))
    }

    /// No open lanes available — either no sessions staked or sessions syncing.
    pub fn global_capacity_reached(active: usize, max: usize) -> Self {
        let msg = if max == 0 {
            "No active sessions. Your sessions may have expired — check the Sessions page to reclaim staked MOR.".to_string()
        } else {
            format!(
                "All lanes busy ({}/{}). Try again in a moment.",
                active, max
            )
        };
        Self::sdk("no_open_lane", msg)
            .with_retry_after(1000)
            .with_context(serde_json::json!({
                "global_active": active,
                "global_max": max,
            }))
    }

    /// Model not found in catalog.
    pub fn model_not_found(model: &str) -> Self {
        Self::sdk("model_not_found", format!("Model not found: {}", model))
            .with_model(model.to_string())
    }

    /// Session expired.
    pub fn session_expired(session_id: &str, model: &str) -> Self {
        Self::sdk(
            "session_expired",
            format!("Session expired: {}", session_id),
        )
        .with_model(model.to_string())
        .with_context(serde_json::json!({ "session_id": session_id }))
    }

    /// Insufficient balance.
    pub fn insufficient_balance(token: &str, have: &str, need: &str) -> Self {
        Self::sdk(
            "insufficient_balance",
            format!("Insufficient {}: have {}, need {}", token, have, need),
        )
    }

    /// Config error.
    pub fn config(message: impl Into<String>) -> Self {
        Self::sdk("config_error", message)
    }

    // =========================================================================
    // Common provider errors
    // =========================================================================

    /// Provider timeout.
    pub fn provider_timeout(provider_id: &str, timeout_ms: u64) -> Self {
        Self::provider(
            "provider_timeout",
            format!("No response after {}ms", timeout_ms),
            provider_id,
        )
    }

    /// Provider HTTP error.
    pub fn provider_http(provider_id: &str, status: u16, message: impl Into<String>) -> Self {
        Self::provider("provider_http_error", message, provider_id).with_status(status)
    }

    /// Provider unreachable.
    pub fn provider_unreachable(provider_id: &str, reason: impl Into<String>) -> Self {
        Self::provider("provider_unreachable", reason, provider_id)
    }

    /// No providers available for model.
    pub fn no_providers(model: &str) -> Self {
        Self::sdk(
            "no_providers",
            format!("No providers available for model: {}", model),
        )
        .with_model(model.to_string())
    }
}
