//! OpenAI-compatible inference dispatch.

mod chat;
mod phases;
pub mod provider_quirks;
mod stream;
mod types;

pub use chat::{chat, chat_with_claim, chat_with_source};
pub use stream::{chat_stream, StreamMeta};
pub use types::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_thinking_with_tags() {
        let (thinking, content) =
            extract_thinking("<think>I need to reason about this</think>The answer is 42.");
        assert_eq!(thinking.unwrap(), "I need to reason about this");
        assert_eq!(content, "The answer is 42.");
    }

    #[test]
    fn test_extract_thinking_no_tags() {
        let (thinking, content) = extract_thinking("Just a normal response.");
        assert!(thinking.is_none());
        assert_eq!(content, "Just a normal response.");
    }

    #[test]
    fn test_extract_thinking_empty_think() {
        let (thinking, content) = extract_thinking("<think></think>The answer.");
        assert_eq!(thinking.unwrap(), "");
        assert_eq!(content, "The answer.");
    }

    #[test]
    fn test_extract_thinking_multiline() {
        let input =
            "<think>\nStep 1: Consider X\nStep 2: Consider Y\n</think>\n\nHere is the answer.";
        let (thinking, content) = extract_thinking(input);
        assert!(thinking.unwrap().contains("Step 1"));
        assert!(content.contains("Here is the answer"));
    }

    #[test]
    fn test_extract_thinking_unclosed() {
        let (thinking, content) = extract_thinking("<think>unfinished reasoning without close tag");
        assert!(thinking.is_none());
        assert_eq!(content, "<think>unfinished reasoning without close tag");
    }
}
