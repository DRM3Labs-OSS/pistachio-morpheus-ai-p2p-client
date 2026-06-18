//! Classification enums for static model metadata (family/size/capability/
//! mode/context-tier/speed-tier).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Model family classification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModelFamily {
    #[default]
    Llama,
    Qwen,
    Mistral,
    Hermes,
    Glm,
    Gpt,
    Kimi,
    MiniMax,
    Venice,
    DeepSeek,
    Claude,
    Gemini,
    Other(String),
}

impl ModelFamily {
    /// Parse family from model ID.
    pub fn from_model_id(id: &str) -> Self {
        let lower = id.to_lowercase();
        if lower.contains("llama") {
            Self::Llama
        } else if lower.contains("qwen") {
            Self::Qwen
        } else if lower.contains("mistral") {
            Self::Mistral
        } else if lower.contains("hermes") {
            Self::Hermes
        } else if lower.contains("glm") {
            Self::Glm
        } else if lower.contains("gpt") {
            Self::Gpt
        } else if lower.contains("kimi") {
            Self::Kimi
        } else if lower.contains("minimax") {
            Self::MiniMax
        } else if lower.contains("venice") {
            Self::Venice
        } else if lower.contains("deepseek") {
            Self::DeepSeek
        } else if lower.contains("claude") {
            Self::Claude
        } else if lower.contains("gemini") {
            Self::Gemini
        } else {
            Self::Other(id.split('-').next().unwrap_or("unknown").to_string())
        }
    }
}

/// Model size classification based on parameter count.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModelSize {
    /// < 7B parameters
    Tiny,
    /// 7-13B parameters
    #[default]
    Small,
    /// 14-32B parameters
    Medium,
    /// 33-70B parameters
    Large,
    /// 71-200B parameters
    XLarge,
    /// > 200B parameters (MoE or massive models)
    Massive,
}

impl ModelSize {
    /// Classify size from parameter count in billions.
    pub fn from_params(params_b: f32) -> Self {
        if params_b < 7.0 {
            Self::Tiny
        } else if params_b < 14.0 {
            Self::Small
        } else if params_b < 33.0 {
            Self::Medium
        } else if params_b < 71.0 {
            Self::Large
        } else if params_b < 200.0 {
            Self::XLarge
        } else {
            Self::Massive
        }
    }

    /// Estimate size from model ID.
    pub fn from_model_id(id: &str) -> Self {
        // Try to extract parameter count from ID
        let lower = id.to_lowercase();

        // Look for patterns like "70b", "3b", "405b", "235b"
        for part in lower.split(&['-', '_', '.'][..]) {
            if part.ends_with('b') {
                if let Ok(num) = part.trim_end_matches('b').parse::<f32>() {
                    return Self::from_params(num);
                }
            }
        }

        // Default to medium if we can't determine
        Self::Medium
    }
}

/// Model capability flags.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Supports structured/JSON output
    StructuredOutput,
    /// Good at reasoning tasks
    Reasoning,
    /// Good at code generation
    Code,
    /// Multilingual support
    Multilingual,
    /// Agentic/tool use
    Agents,
    /// Vision/image input
    Vision,
    /// Audio input/output
    Audio,
    /// Function calling
    FunctionCalling,
    /// Long context (> 100k)
    LongContext,
    /// Web search capability
    WebSearch,
}

/// Supported interaction modes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModelMode {
    Chat,
    Completion,
    Embedding,
    Image,
    Audio,
    Video,
}

/// Context window size tier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ContextTier {
    /// < 8k tokens
    Small,
    /// 8k-32k tokens
    Medium,
    /// 32k-128k tokens
    #[default]
    Large,
    /// 128k-256k tokens
    Huge,
    /// > 256k tokens
    Massive,
}

impl ContextTier {
    /// Classify from token count.
    pub fn from_tokens(tokens: u32) -> Self {
        if tokens < 8000 {
            Self::Small
        } else if tokens < 32000 {
            Self::Medium
        } else if tokens < 128000 {
            Self::Large
        } else {
            Self::Massive
        }
    }
}

/// Speed vs quality tradeoff tier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpeedTier {
    /// Optimized for speed, lower quality
    Fast,
    /// Balance of speed and quality
    #[default]
    Balanced,
    /// Optimized for quality, slower
    Quality,
}
