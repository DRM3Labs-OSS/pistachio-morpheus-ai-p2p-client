//! Anthropic Messages API compatibility layer.
//!
//! Provides translation between Anthropic's `/v1/messages` format and
//! our internal OpenAI-compatible types. This allows Claude Code to use
//! Pistachio by setting:
//!
//! ```bash
//! ANTHROPIC_BASE_URL=http://localhost:19377/inference
//! ```
//!
//! The endpoint `/inference/v1/messages` accepts Anthropic format and
//! translates to/from our internal `ChatRequest`/`ChatResponse` types.
//!
//! ## Format Differences
//!
//! | Anthropic | Internal (OpenAI) |
//! |-----------|-------------------|
//! | `system` (top-level string) | `messages[0].role="system"` |
//! | `content` (array of blocks) | `content` (string) |
//! | `usage.input_tokens` | `usage.prompt_tokens` |
//! | Response `content[]` | Response `choices[].message` |

mod convert;
mod types;

pub use convert::{from_anthropic, to_anthropic};
pub use types::{
    AnthropicContent, AnthropicMessage, AnthropicRequest, AnthropicResponse, AnthropicSystem,
    AnthropicUsage, ContentBlock, ImageSource, ResponseContentBlock, SystemBlock,
};
