//! Type definitions for OpenAI-compatible inference.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Message role in a conversation.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    System,
    User,
    Assistant,
}

fn deserialize_null_default<'de, D, T>(deserializer: D) -> std::result::Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    let opt = Option::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

/// A message in a conversation.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Message {
    pub role: MessageRole,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub content: String,
    /// Multimodal image attachments returned by image-generation models (e.g. OpenRouter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<serde_json::Value>>,
    /// Multimodal video attachments returned by video-generation models.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub videos: Option<Vec<serde_json::Value>>,
    /// Single video/audio or provider-specific multimodal fields preserved verbatim.
    #[serde(flatten)]
    #[schemars(skip)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Message {
    /// Create a system message.
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::System,
            content: content.into(),
            images: None,
            videos: None,
            extra: serde_json::Map::new(),
        }
    }

    /// Create a user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::User,
            content: content.into(),
            images: None,
            videos: None,
            extra: serde_json::Map::new(),
        }
    }

    /// Create an assistant message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::Assistant,
            content: content.into(),
            images: None,
            videos: None,
            extra: serde_json::Map::new(),
        }
    }

    /// True if this message carries any non-text media (images, videos, audio, etc.).
    pub fn has_media(&self) -> bool {
        self.images.as_ref().is_some_and(|v| !v.is_empty())
            || self.videos.as_ref().is_some_and(|v| !v.is_empty())
            || self.extra.contains_key("video")
            || self.extra.contains_key("audio")
            || self.extra.contains_key("media")
    }
}

/// Chat completion request (OpenAI-compatible).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ChatRequest {
    /// Model ID to use
    pub model: String,

    /// Messages in the conversation
    pub messages: Vec<Message>,

    /// Sampling temperature (0.0 - 2.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,

    /// Maximum tokens to generate
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,

    /// Top-p sampling
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,

    /// Whether to stream response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Stop sequences
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<Vec<String>>,

    /// Requested output modalities (e.g. `["image", "text"]` or `["video", "text"]`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modalities: Option<Vec<String>>,

    /// Optional image generation parameters (e.g. aspect_ratio, size)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_config: Option<serde_json::Value>,

    /// Force a specific session ID for inference (canary testing).
    /// When set, the inference path uses this session directly instead of
    /// model-name lookup from the pool.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,

    #[serde(default)]
    pub direct: bool,
}

/// Token usage statistics.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// A choice in the response.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Choice {
    pub index: usize,
    pub message: Message,
    pub finish_reason: String,
}

/// Chat completion response (OpenAI-compatible).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChatResponse {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub model: String,
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub usage: Usage,
}

/// A chunk in a streaming response.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChatChunk {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<ChunkChoice>,
}

/// A choice in a streaming chunk.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChunkChoice {
    pub index: usize,
    pub delta: ChunkDelta,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
}

/// Delta content in a streaming chunk.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChunkDelta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<MessageRole>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    /// OpenAI / DeepSeek / vLLM standard reasoning delta field, mirrored alongside
    /// `thinking` so external OpenAI SDKs and Pistachio UI both work natively.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    /// Streaming image outputs (e.g. OpenRouter image-generation deltas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<serde_json::Value>>,
    /// Streaming video outputs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub videos: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InferenceStep {
    SelectSession,
    ClaimLane,
    InitProvider,
    SendPrompt,
    Decrypt,
    ParseResponse,
    Complete,
    Failed,
}

/// Extract `<think>...</think>` block from content, returning (thinking, remaining_content).
pub fn extract_thinking(content: &str) -> (Option<String>, String) {
    if let Some(start) = content.find("<think>") {
        if let Some(end) = content.find("</think>") {
            let thinking = content[start + 7..end].trim().to_string();
            let remaining = format!("{}{}", &content[..start], &content[end + 8..])
                .trim()
                .to_string();
            return (Some(thinking), remaining);
        }
    }
    (None, content.to_string())
}
