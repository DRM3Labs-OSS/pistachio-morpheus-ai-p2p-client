//! Anthropic Messages API request/response wire types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

// ============================================================================
// Anthropic Request Types
// ============================================================================

/// Anthropic Messages API request.
///
/// See: https://docs.anthropic.com/en/api/messages
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnthropicRequest {
    /// Model ID (e.g., "claude-opus-4-6")
    pub model: String,

    /// Maximum tokens to generate (required by Anthropic)
    pub max_tokens: u32,

    /// Conversation messages
    pub messages: Vec<AnthropicMessage>,

    /// System prompt (top-level in Anthropic — string or array of text blocks)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<AnthropicSystem>,

    /// Sampling temperature (0.0 - 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,

    /// Top-p sampling
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,

    /// Top-k sampling
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,

    /// Stop sequences
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_sequences: Option<Vec<String>>,

    /// Whether to stream SSE events
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Metadata (passed through)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

/// System prompt can be a plain string or an array of content blocks (as sent by Claude Code).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum AnthropicSystem {
    Text(String),
    Blocks(Vec<SystemBlock>),
}

/// A block inside an array-form Anthropic `system` prompt.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SystemBlock {
    #[serde(rename = "type")]
    pub block_type: String,
    pub text: String,
}

/// A message in Anthropic format.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnthropicMessage {
    /// Role: "user" or "assistant"
    pub role: String,

    /// Content - can be string or array of content blocks
    pub content: AnthropicContent,
}

/// Content can be a simple string or array of typed blocks.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum AnthropicContent {
    /// Simple text content
    Text(String),
    /// Array of content blocks (text, image, etc.)
    Blocks(Vec<ContentBlock>),
}

/// A content block in a message.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type")]
pub enum ContentBlock {
    /// Text content block
    #[serde(rename = "text")]
    Text { text: String },

    /// Image content block (base64 or URL)
    #[serde(rename = "image")]
    Image { source: ImageSource },

    /// Tool use block (from assistant)
    #[serde(rename = "tool_use")]
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
    },

    /// Tool result block (from user)
    #[serde(rename = "tool_result")]
    ToolResult {
        tool_use_id: String,
        content: String,
    },
}

/// Image source for image content blocks.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ImageSource {
    #[serde(rename = "type")]
    pub source_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

// ============================================================================
// Anthropic Response Types
// ============================================================================

/// Anthropic Messages API response.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnthropicResponse {
    /// Unique message ID
    pub id: String,

    /// Object type (always "message")
    #[serde(rename = "type")]
    pub response_type: String,

    /// Role (always "assistant")
    pub role: String,

    /// Response content blocks
    pub content: Vec<ResponseContentBlock>,

    /// Model used
    pub model: String,

    /// Stop reason: "end_turn", "max_tokens", "stop_sequence"
    pub stop_reason: String,

    /// Stop sequence that triggered (if any)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_sequence: Option<String>,

    /// Token usage
    pub usage: AnthropicUsage,

    /// Pistachio session metadata (DRM3 extension)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub _pistachio: Option<serde_json::Value>,

    /// DRM3 provenance receipt (Ed25519 signed)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub _drm3_provenance: Option<serde_json::Value>,
}

/// A content block in the response.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type")]
pub enum ResponseContentBlock {
    /// Text content
    #[serde(rename = "text")]
    Text { text: String },

    /// Tool use request
    #[serde(rename = "tool_use")]
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
    },
}

/// Token usage in Anthropic format.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnthropicUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_creation_input_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read_input_tokens: Option<u32>,
}
