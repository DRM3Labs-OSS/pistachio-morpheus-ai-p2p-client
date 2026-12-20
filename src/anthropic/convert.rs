//! Translation between Anthropic and internal OpenAI-compatible types.

use crate::inference::{ChatRequest, ChatResponse, Message, MessageRole};

use super::types::{
    AnthropicContent, AnthropicRequest, AnthropicResponse, AnthropicSystem, AnthropicUsage,
    ContentBlock, ResponseContentBlock,
};

/// Convert Anthropic request to internal ChatRequest.
pub fn from_anthropic(req: AnthropicRequest) -> ChatRequest {
    let mut messages = Vec::new();

    // Add system message if present (Anthropic accepts string or array of text blocks)
    if let Some(system) = req.system {
        let system_text = match system {
            AnthropicSystem::Text(s) => s,
            AnthropicSystem::Blocks(blocks) => blocks
                .into_iter()
                .map(|b| b.text)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        if !system_text.is_empty() {
            messages.push(Message::system(system_text));
        }
    }

    // Convert messages
    for msg in req.messages {
        let role = match msg.role.as_str() {
            "user" => MessageRole::User,
            "assistant" => MessageRole::Assistant,
            "system" => MessageRole::System,
            _ => MessageRole::User, // Default to user for unknown roles
        };

        // Extract text content
        let content = match msg.content {
            AnthropicContent::Text(text) => text,
            AnthropicContent::Blocks(blocks) => {
                // Concatenate all text blocks
                blocks
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::Text { text } => Some(text.as_str()),
                        ContentBlock::ToolResult { content, .. } => Some(content.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        };

        messages.push(Message {
            role,
            content,
            images: None,
            videos: None,
            extra: serde_json::Map::new(),
        });
    }

    ChatRequest {
        model: req.model,
        messages,
        temperature: req.temperature,
        max_tokens: Some(req.max_tokens),
        top_p: req.top_p,
        stream: req.stream,
        stop: req.stop_sequences,
        modalities: None,
        image_config: None,
        session_id: None,
        direct: false,
    }
}

/// Convert internal ChatResponse to Anthropic response.
pub fn to_anthropic(resp: ChatResponse) -> AnthropicResponse {
    // Get the first choice (Anthropic doesn't have multiple choices)
    let choice = resp.choices.first();

    let content = match choice {
        Some(c) => vec![ResponseContentBlock::Text {
            text: c.message.content.clone(),
        }],
        None => vec![],
    };

    let stop_reason = match choice {
        Some(c) => match c.finish_reason.as_str() {
            "stop" => "end_turn",
            "length" => "max_tokens",
            other => other,
        },
        None => "end_turn",
    }
    .to_string();

    AnthropicResponse {
        id: resp.id,
        response_type: "message".to_string(),
        role: "assistant".to_string(),
        content,
        model: resp.model,
        stop_reason,
        stop_sequence: None,
        usage: AnthropicUsage {
            input_tokens: resp.usage.prompt_tokens,
            output_tokens: resp.usage.completion_tokens,
            cache_creation_input_tokens: None,
            cache_read_input_tokens: None,
        },
        _pistachio: None,
        _drm3_provenance: None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::{AnthropicMessage, ContentBlock};
    use super::*;
    use crate::inference::{Choice, Usage};

    #[test]
    fn test_simple_request_translation() {
        let anthropic_req = AnthropicRequest {
            model: "llama-3.3-70b".to_string(),
            max_tokens: 1024,
            messages: vec![AnthropicMessage {
                role: "user".to_string(),
                content: AnthropicContent::Text("Hello!".to_string()),
            }],
            system: Some(AnthropicSystem::Text("You are helpful.".to_string())),
            temperature: Some(0.7),
            top_p: None,
            top_k: None,
            stop_sequences: None,
            stream: None,
            metadata: None,
        };

        let chat_req = from_anthropic(anthropic_req);

        assert_eq!(chat_req.model, "llama-3.3-70b");
        assert_eq!(chat_req.max_tokens, Some(1024));
        assert_eq!(chat_req.messages.len(), 2); // system + user
        assert_eq!(chat_req.messages[0].role, MessageRole::System);
        assert_eq!(chat_req.messages[0].content, "You are helpful.");
        assert_eq!(chat_req.messages[1].role, MessageRole::User);
        assert_eq!(chat_req.messages[1].content, "Hello!");
    }

    #[test]
    fn test_response_translation() {
        let chat_resp = ChatResponse {
            id: "chatcmpl-123".to_string(),
            object: "chat.completion".to_string(),
            created: 1234567890,
            model: "llama-3.3-70b".to_string(),
            choices: vec![Choice {
                index: 0,
                message: Message::assistant("Hello! How can I help?"),
                finish_reason: "stop".to_string(),
            }],
            usage: Usage {
                prompt_tokens: 10,
                completion_tokens: 20,
                total_tokens: 30,
            },
        };

        let anthropic_resp = to_anthropic(chat_resp);

        assert_eq!(anthropic_resp.id, "chatcmpl-123");
        assert_eq!(anthropic_resp.response_type, "message");
        assert_eq!(anthropic_resp.role, "assistant");
        assert_eq!(anthropic_resp.stop_reason, "end_turn");
        assert_eq!(anthropic_resp.usage.input_tokens, 10);
        assert_eq!(anthropic_resp.usage.output_tokens, 20);

        match &anthropic_resp.content[0] {
            ResponseContentBlock::Text { text } => {
                assert_eq!(text, "Hello! How can I help?");
            }
            _ => panic!("Expected text block"),
        }
    }

    #[test]
    fn test_content_blocks_translation() {
        let anthropic_req = AnthropicRequest {
            model: "test".to_string(),
            max_tokens: 100,
            messages: vec![AnthropicMessage {
                role: "user".to_string(),
                content: AnthropicContent::Blocks(vec![
                    ContentBlock::Text {
                        text: "Part 1".to_string(),
                    },
                    ContentBlock::Text {
                        text: "Part 2".to_string(),
                    },
                ]),
            }],
            system: None,
            temperature: None,
            top_p: None,
            top_k: None,
            stop_sequences: None,
            stream: None,
            metadata: None,
        };

        let chat_req = from_anthropic(anthropic_req);

        assert_eq!(chat_req.messages.len(), 1);
        assert_eq!(chat_req.messages[0].content, "Part 1\nPart 2");
    }

    #[test]
    fn test_system_blocks_translation() {
        let json = serde_json::json!({
            "model": "deepseek-v4-flash",
            "max_tokens": 256,
            "stream": true,
            "system": [
                { "type": "text", "text": "You are Claude Code." },
                { "type": "text", "text": "Be concise." }
            ],
            "messages": [
                { "role": "user", "content": "Hello" }
            ]
        });
        let req: AnthropicRequest = serde_json::from_value(json).expect("valid AnthropicRequest");
        assert_eq!(req.stream, Some(true));
        let chat_req = from_anthropic(req);
        assert_eq!(chat_req.messages.len(), 2);
        assert_eq!(chat_req.messages[0].role, MessageRole::System);
        assert_eq!(
            chat_req.messages[0].content,
            "You are Claude Code.\nBe concise."
        );
    }
}
