//! Small constructors for the SSE chunks emitted by the streaming path.

use super::{ChatChunk, ChunkChoice, ChunkDelta, MessageRole};

fn chunk(
    id: &str,
    created: u64,
    model: &str,
    delta: ChunkDelta,
    finish: Option<&str>,
) -> ChatChunk {
    ChatChunk {
        id: id.to_string(),
        object: "chat.completion.chunk".to_string(),
        created,
        model: model.to_string(),
        choices: vec![ChunkChoice {
            index: 0,
            delta,
            finish_reason: finish.map(|s| s.to_string()),
        }],
    }
}

/// Opening chunk announcing the assistant role.
pub(super) fn role_chunk(id: &str, created: u64, model: &str) -> ChatChunk {
    chunk(
        id,
        created,
        model,
        ChunkDelta {
            role: Some(MessageRole::Assistant),
            content: None,
            thinking: None,
            reasoning_content: None,
            images: None,
            videos: None,
        },
        None,
    )
}

/// A chunk carrying reasoning ("thinking") text.
pub(super) fn thinking_chunk(id: &str, created: u64, model: &str, text: String) -> ChatChunk {
    chunk(
        id,
        created,
        model,
        ChunkDelta {
            role: None,
            content: None,
            thinking: Some(text.clone()),
            reasoning_content: Some(text),
            images: None,
            videos: None,
        },
        None,
    )
}

/// A chunk carrying response content.
pub(super) fn content_chunk(id: &str, created: u64, model: &str, text: String) -> ChatChunk {
    chunk(
        id,
        created,
        model,
        ChunkDelta {
            role: None,
            content: Some(text),
            thinking: None,
            reasoning_content: None,
            images: None,
            videos: None,
        },
        None,
    )
}

/// A chunk carrying generated media (`images` and/or `videos`).
pub(super) fn media_chunk(
    id: &str,
    created: u64,
    model: &str,
    images: Option<Vec<serde_json::Value>>,
    videos: Option<Vec<serde_json::Value>>,
) -> ChatChunk {
    chunk(
        id,
        created,
        model,
        ChunkDelta {
            role: None,
            content: None,
            thinking: None,
            reasoning_content: None,
            images,
            videos,
        },
        None,
    )
}

/// Terminal chunk carrying the given finish reason.
pub(super) fn finish_chunk(id: &str, created: u64, model: &str, reason: &str) -> ChatChunk {
    chunk(
        id,
        created,
        model,
        ChunkDelta {
            role: None,
            content: None,
            thinking: None,
            reasoning_content: None,
            images: None,
            videos: None,
        },
        Some(reason),
    )
}
