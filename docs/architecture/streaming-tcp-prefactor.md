# Streaming TCP Reads — Status & Design

## Current State

The HTTP path (`/inference/v1/chat/completions` with `stream=true`) still
reads each MOR RPC response as a single JSON blob: the provider generates the
entire response, sends it back over TCP, and Pistachio waits for the complete
response. The SSE stream presented to HTTP clients is then **simulated** by
chopping the finished response into chunks (`src/inference/stream/mod.rs` calls
`initiate_and_prompt`, then `src/inference/stream/sse.rs` emits the role /
content / stop chunks).

The Go proxy-router supports per-token streaming over TCP. Each token is
individually ECIES-encrypted, ECDSA-signed, wrapped in a JSON-RPC message, and
sent as a separate TCP write. The consumer side reads in a loop until a
`[DONE]` control message. After the first chunk arrives, the read deadline is
cleared — subsequent tokens can flow indefinitely.

**What is already built:** the low-level streaming TCP reader exists.
`MorRpc::send_streaming()` (`src/morrpc/tcp/stream.rs`) reads individually-
encrypted JSON-RPC chunks in a loop, keeps the write half open, and ends on
`[DONE]`. `ProviderClient::initiate_and_prompt_streaming()`
(`src/provider/prompt/streaming.rs`) does the session.request handshake and
returns a channel of decrypted chunks.

**What remains:** the HTTP SSE path does not yet call
`initiate_and_prompt_streaming()` — it still uses the single-blob
`initiate_and_prompt` and simulates streaming. Wiring the SSE generator to the
streaming reader is the remaining work described below.

## Why It Matters

- **Timeout**: Pistachio's 120s timeout applies to the full response. A 1,500-token response taking 60s to generate succeeds. A 3,000-token response taking 150s times out — even though the provider is actively generating tokens. With streaming, the first token arrives in 1-2s and resets the deadline.
- **UX**: Users see nothing for 10-30 seconds then the entire response dumps at once. With streaming, tokens appear as they're generated.
- **Success rate**: Our throughput audit shows degraded rates above 750 output tokens. Streaming would improve this because the consumer knows the provider is responding (first token arrived) vs dead (no first token within timeout).

## Implementation status

### 1. `src/morrpc/tcp/stream.rs` — streaming read method (DONE)

`MorRpc::send_streaming()`:
- Does NOT shut down the write half (the connection stays open for streaming)
- Reads JSON-RPC messages in a loop, framing each via `find_json_end`
- Per message: verify signature, decrypt ECIES, parse as a streaming chunk
- Yields chunks via a `tokio::sync::mpsc` channel
- Ends on the `[DONE]` marker
- Resets the read deadline after the first chunk arrives
- 30s timeout for the first chunk, no timeout for subsequent chunks (matching Go)

For non-streaming requests (`session.request`, `session.report`), the existing
`send_with_context()` still shuts down the write half — that behavior is
correct and unchanged.

### 2. ECIES per-chunk decryption (DONE)

Each chunk is decrypted individually with the same ECIES key exchange from
`session.request`. The ECIES decrypt path handles arbitrary-length payloads, so
it is called once per chunk inside `send_streaming` rather than once per
response.

### 3. `src/provider/prompt/streaming.rs` — streaming prompt method (DONE)

`ProviderClient::initiate_and_prompt_streaming()`:
- Does the same session.request handshake as the non-streaming path
- Calls `self.mor_rpc.send_streaming()` for the prompt
- Returns a channel of decrypted chunks instead of a single JSON value

### 4. `src/inference/stream/mod.rs` — wire the SSE path to it (REMAINING)

Currently simulates streaming — `src/inference/stream/mod.rs` fetches the whole
response, then `src/inference/stream/sse.rs` emits it as SSE chunks:
```rust
let response_json = provider_client.initiate_and_prompt(...).await?;
// then yield sse::role_chunk / content_chunk / stop_chunk over the finished text
```

Remaining change — call the streaming method and pass chunks through as they
arrive:
```rust
let mut chunks = provider_client.initiate_and_prompt_streaming(...).await?;
// yield each chunk as it arrives from TCP
```

The existing chunk structure (`ChatChunk`, `ChunkChoice`, `ChunkDelta`) is correct and stays.

### 5. Non-streaming path (no change)

The non-streaming path (`stream=false`) continues to use the existing
`send_with_context()` → single-blob response. No change needed.

## Go Reference Implementation

Key files in `Morpheus-Lumerin-Node/proxy-router/`:

- `internal/proxyapi/proxy_sender.go:707` — `rpcRequestStreamV2()`: consumer-side TCP streaming reader. Uses `json.Decoder` in a loop, handles per-chunk decryption, processes `[DONE]`.
- `internal/proxyapi/proxy_receiver.go:264-286` — provider-side streaming writer. Each LLM chunk → encrypt → sign → JSON-RPC → TCP write.
- `internal/aiengine/openai.go:139` — `readStream()`: reads SSE from LLM backend, calls callback per chunk.
- Consumer timeout: `CNODE_PNODE_TIMEOUT=90s` for first response, then deadline cleared (`conn.SetReadDeadline(time.Time{})`) — no timeout for subsequent chunks.
- Provider timeout: `LLM_TIMEOUT=240s` wraps the entire LLM request (both streaming and non-streaming).

## Per-Chunk TCP Message Format

Each streaming chunk from the provider is a complete JSON-RPC response:

```json
{
  "id": "request-uuid",
  "result": {
    "message": "<ECIES-encrypted-chunk-hex>",
    "signature": "<ECDSA-sig-hex>",
    "timestamp": 1780147930096
  }
}
```

The `message` field contains ECIES-encrypted JSON — when decrypted, it's an OpenAI streaming chunk:

```json
{"id":"chatcmpl-xxx","choices":[{"delta":{"content":"Hello"},"index":0}]}
```

The final chunk's decrypted message is `[DONE]` (the literal string, not JSON).

## Risks

1. **ECIES key reuse across chunks**: The provider encrypts each chunk with the consumer's public key from the session.request exchange. Verify that our ECIES implementation handles multiple independent encryptions with the same key pair.
2. **Write shutdown**: The current code shuts down the write half after sending the prompt. Streaming requires the connection to stay fully open. This is a protocol-level change — get it wrong and the provider drops the connection.
3. **Buffering**: The JSON decoder needs to handle partial reads (a TCP read may contain half a JSON message). The Go implementation uses `json.Decoder` which handles this natively. In Rust, `serde_json::StreamDeserializer` or manual buffering with `serde_json::from_slice` in a loop.
4. **Backward compatibility**: Some providers may not support streaming and still return a single blob. The streaming reader should handle both: if it gets one complete JSON-RPC response with no `[DONE]`, treat it as non-streaming and return the full response.

## Remaining Scope

The TCP-level streaming reader and the streaming prompt method are already
built (`src/morrpc/tcp/stream.rs`, `src/provider/prompt/streaming.rs`). What is
left is wiring the HTTP SSE generator to them:

- `src/inference/stream/mod.rs`: ~50 lines to replace simulated streaming with
  a real pass-through over `initiate_and_prompt_streaming()`
- Testing: manual against DRM3 pnode (which supports streaming via Lumerin Node v7.1.0)
- Total: ~300 lines of new code, ~100 lines of replaced code
