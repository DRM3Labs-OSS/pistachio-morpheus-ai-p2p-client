//! TCP transport for the MOR RPC protocol.
//!
//! Split by responsibility:
//! - `framing` — JSON object boundary detection / buffer whitespace trimming
//! - `send` — request/response (single response, write half shut down)
//! - `stream` — streaming response (write half shut down, read half kept open)

mod framing;
mod send;
mod stream;
