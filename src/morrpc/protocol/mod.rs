//! MOR RPC protocol message construction and high-level request flows.
//!
//! - `messages` — signed RPC message builders + response parsing
//! - `flow` — multi-step flows (session init + prompt, encrypted prompt, prompt)

mod flow;
mod messages;

#[derive(Default, Clone)]
pub struct TcpContext {
    pub session_id: Option<String>,
    pub bid_id: Option<String>,
    pub model_id: Option<String>,
}
