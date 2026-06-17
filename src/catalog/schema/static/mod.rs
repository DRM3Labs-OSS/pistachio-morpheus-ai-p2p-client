//! Schema 1: Static model metadata.
//!
//! This is the canonical, documented information about a model.
//! It comes from official documentation and does not change at runtime.
//!
//! Source: `model-catalog/catalogs/*.json`

mod enums;

pub use enums::{Capability, ContextTier, ModelFamily, ModelMode, ModelSize, SpeedTier};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Static model metadata - Schema Level 1.
///
/// This data comes from official documentation and is considered immutable
/// at runtime. Updates require catalog file changes.
///
/// `deny_unknown_fields` is intentional: any runtime data (status, lanes,
/// test results, verification timestamps) belongs on ProbedModel / the
/// `/admin/api/models` response, not in the baked-in JSON. A JSON field
/// that is not declared here will now fail to parse at startup, instead of
/// silently no-op'ing as it did before v0.11.19.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StaticModel {
    /// Unique model identifier (primary key)
    pub id: String,

    /// Human-readable display name
    pub display_name: String,

    /// Model family (inferred from id if not specified)
    #[serde(default)]
    pub family: ModelFamily,

    /// Size classification (inferred from params if not specified)
    #[serde(default)]
    pub size: ModelSize,

    /// Parameter count in billions (if known)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params_b: Option<f32>,

    /// Context window in tokens
    #[serde(alias = "contextWindow")]
    pub context_length: u32,

    /// Maximum output tokens
    pub max_output: u32,

    /// Model capabilities
    #[serde(default)]
    pub capabilities: Vec<Capability>,

    /// Supported interaction modes
    #[serde(default)]
    pub modes: Vec<ModelMode>,

    /// Context tier classification
    pub context_tier: ContextTier,

    /// Speed tier classification
    pub speed_tier: SpeedTier,

    /// Provider that hosts this model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,

    /// Whether model is deprecated
    #[serde(default)]
    pub deprecated: bool,

    /// Deprecation notice
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deprecation_notice: Option<String>,

    /// Free-form annotation describing known quirks, capabilities, or caveats
    /// of the model (e.g. "Uses reasoning_content field"). NOT a health
    /// indicator. Operational health lives on ProbedModel and is surfaced
    /// by `/admin/api/models`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,

    /// Permanently hidden from UI surfaces. Used for models that resolve
    /// historically (receipts, old sessions) but should not be offered for
    /// new staking. Different from runtime-degraded hiding, which lives on
    /// ProbedModel.health.
    #[serde(default)]
    pub hidden: bool,
}

impl StaticModel {
    /// Create a minimal static model with inferred values.
    pub fn from_id(id: &str) -> Self {
        let family = ModelFamily::from_model_id(id);
        let size = ModelSize::from_model_id(id);

        Self {
            id: id.to_string(),
            display_name: id.to_string(),
            family,
            size,
            params_b: None,
            context_length: 128000, // Default assumption
            max_output: 4096,
            capabilities: vec![Capability::StructuredOutput],
            modes: vec![ModelMode::Chat],
            context_tier: ContextTier::Large,
            speed_tier: SpeedTier::Balanced,
            provider: None,
            deprecated: false,
            deprecation_notice: None,
            note: None,
            hidden: false,
        }
    }
}
