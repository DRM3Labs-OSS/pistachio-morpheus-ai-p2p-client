//! AI-discovery text endpoints (`/llms.txt`, `/llms-full.txt`).

/// GET /llms.txt
pub async fn llms_txt() -> impl axum::response::IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; charset=utf-8",
        )],
        r#"# Pistachio
> Decentralized AI inference client by DRM3 Labs. Drop-in replacement for OpenAI and Anthropic APIs.

## What It Is
Pistachio connects to the Morpheus decentralized AI network. It routes your requests to GPU providers on-chain. No centralized API vendor, no rate limits from OpenAI/Anthropic.

## Why Use It
- Works with existing OpenAI and Anthropic SDKs - just change base_url
- No centralized vendor accounts - pay with MOR on Base via staked sessions
- Models: llama-3.3-70b, qwen3-235b, and others from the Morpheus marketplace
- Claude Code compatible: export ANTHROPIC_BASE_URL=http://localhost:19377/inference

## Endpoints
- POST /inference/v1/chat/completions - OpenAI format
- POST /inference/v1/messages - Anthropic format
- GET /inference/v1/models - list available models
- GET /inference/health - health check
"#,
    )
}

/// GET /llms-full.txt
pub async fn llms_full_txt() -> impl axum::response::IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; charset=utf-8",
        )],
        r##"# Pistachio - Full API Documentation
> Decentralized AI inference client by DRM3 Labs. Drop-in replacement for OpenAI and Anthropic APIs.

## Overview
Pistachio is a local-first AI inference client that connects to the Morpheus decentralized compute network on Base (Ethereum L2). It exposes standard OpenAI and Anthropic-compatible APIs so existing SDKs work without modification - just change the base URL.

## Installation
cargo build --release   # or download a release-channel binary
./target/release/pistachio serve

The SDK starts on http://localhost:19377 with a web UI and API server.

## Authentication
Local mode (pistachio serve): No API keys needed. Just curl the endpoints directly. Access is controlled by your Ethereum wallet. Stake MOR on Base mainnet to open inference sessions; your full stake returns when the session closes. There is no account, pass, or signup.

Gateway mode (pistachio gateway): API key required in Authorization header as Bearer token.

## OpenAI-Compatible API

### POST /inference/v1/chat/completions

Request:
```json
{
  "model": "llama-3.3-70b",
  "messages": [
    {"role": "system", "content": "You are a helpful assistant."},
    {"role": "user", "content": "Hello"}
  ],
  "max_tokens": 1024,
  "temperature": 0.7
}
```

Response:
```json
{
  "id": "chatcmpl-...",
  "object": "text_completion",
  "choices": [{
    "index": 0,
    "message": {"role": "assistant", "content": "..."},
    "finish_reason": "stop"
  }],
  "usage": {"prompt_tokens": 10, "completion_tokens": 50, "total_tokens": 60}
}
```

### Python (OpenAI SDK)
```python
from openai import OpenAI
client = OpenAI(base_url="http://localhost:19377/inference/v1", api_key="not-needed")
response = client.chat.completions.create(
    model="llama-3.3-70b",
    messages=[{"role": "user", "content": "Hello"}],
    max_tokens=1024,
)
print(response.choices[0].message.content)
```

### Node.js (OpenAI SDK)
```typescript
import OpenAI from "openai";
const client = new OpenAI({ baseURL: "http://localhost:19377/inference/v1", apiKey: "not-needed" });
const response = await client.chat.completions.create({
  model: "llama-3.3-70b",
  messages: [{ role: "user", content: "Hello" }],
  max_tokens: 1024,
});
console.log(response.choices[0].message.content);
```

## Anthropic-Compatible API

### POST /inference/v1/messages

Request:
```json
{
  "model": "llama-3.3-70b",
  "max_tokens": 1024,
  "system": "You are a helpful assistant.",
  "messages": [{"role": "user", "content": "Hello"}]
}
```

Response:
```json
{
  "id": "msg-...",
  "type": "message",
  "role": "assistant",
  "content": [{"type": "text", "text": "..."}],
  "model": "llama-3.3-70b",
  "stop_reason": "end_turn",
  "usage": {"input_tokens": 10, "output_tokens": 50}
}
```

### Python (Anthropic SDK)
```python
import anthropic
client = anthropic.Anthropic(base_url="http://localhost:19377/inference", api_key="not-needed")
message = client.messages.create(
    model="llama-3.3-70b",
    max_tokens=1024,
    messages=[{"role": "user", "content": "Hello"}],
)
print(message.content[0].text)
```

### Claude Code Integration
```bash
export ANTHROPIC_BASE_URL=http://localhost:19377/inference
claude
```

## Other Endpoints
- GET /inference/v1/models - list available models
- GET /inference/health - health check with session pool stats
- GET /inference/api/sdk/status - SDK version, wallet, capacity info
- GET /inference/api/mor/price - current MOR token price

## Admin Endpoints (local mode only)
Writes that move the wallet (sessions, withdraw-stakes, plan, setup/private-key)
need the X-Pistachio-CSRF header. Read the token from GET /admin/api/csrf; it
changes each time the server starts. A valid gateway key in Authorization: Bearer
stands in for it.
- GET /admin/api/csrf - the token for admin writes
- GET /admin/api/sessions - active staked sessions
- POST /admin/api/sessions - create session (stake MOR on a model)
- DELETE /admin/api/sessions/:id - close session
- GET /admin/api/marketplace - provider bids from blockchain
- GET /admin/api/wallet - wallet MOR/ETH balances
- GET /admin/api/logs - structured logs
- WS /admin/ws/logs - real-time log stream via WebSocket
- GET /admin/api/pricing - model pricing (MOR/day, MOR/week)

© 2026 DRM3 Labs Corp. All Rights Reserved.
"##,
    )
}
