# Streaming TCP Reads — Prefactor Analysis

## Current State

Pistachio reads MOR RPC responses as a single JSON blob. The provider generates the entire response, then sends it back over TCP. Pistachio waits with a 120-second timeout for the complete response.

The Go proxy-router supports per-token streaming over TCP. Each token is individually ECIES-encrypted, ECDSA-signed, wrapped in a JSON-RPC message, and sent as a separate TCP write. The consumer side reads in a loop until a `[DONE]` control message. After the first chunk arrives, the read deadline is cleared — subsequent tokens can flow indefinitely.

Pistachio does not implement this. Streaming to HTTP clients is simulated by chopping the completed response into chunks.

## Why It Matters

- **Timeout**: Pistachio's 120s timeout applies to the full response. A 1,500-token response taking 60s to generate succeeds. A 3,000-token response taking 150s times out — even though the provider is actively generating tokens. With streaming, the first token arrives in 1-2s and resets the deadline.
- **UX**: Users see nothing for 10-30 seconds then the entire response dumps at once. With streaming, tokens appear as they're generated.
- **Success rate**: Our throughput audit shows degraded rates above 750 output tokens. Streaming would improve this because the consumer knows the provider is responding (first token arrived) vs dead (no first token within timeout).

## Files to Change

### 1. `src/morrpc/tcp.rs` — New streaming read method

Current `send_with_context()` reads one blob:
```
loop { read bytes → append to buf → if valid JSON: break }
```

Need a new `send_streaming()` that:
- Does NOT shutdown the write half (the Go consumer keeps the connection open for streaming)
- Reads JSON-RPC messages in a loop via a JSON decoder
- Each message: verify signature, decrypt ECIES, parse as streaming chunk
- Yields chunks via a channel or async stream
- Looks for `[DONE]` marker to end the stream
- Resets the read deadline after first chunk arrives
- Has a 30s timeout for first chunk and no timeout for subsequent chunks (matching Go's behavior)

The write-shutdown on line 112 is the key issue — Go does NOT shutdown the write side during streaming because the connection remains bidirectional. For non-streaming (session.request, session.report), the current write-shutdown behavior is correct and should be preserved.

### 2. `src/morrpc/crypto.rs` — Per-chunk decryption

Current: decrypt one large ECIES payload.
Streaming: decrypt each chunk individually. Each chunk is independently encrypted with the same ECIES key exchange from `session.request`.

The ECIES decrypt function already handles arbitrary-length payloads. Per-chunk decryption should work without changes — just called once per chunk instead of once per response. Verify with test vectors.

### 3. `src/provider/prompt.rs` — Streaming prompt method

`initiate_and_prompt_inner()` currently calls `self.mor_rpc.send_with_context()` and returns a single `serde_json::Value`.

Need a parallel `initiate_and_prompt_streaming()` that:
- Does the same session.request handshake (non-streaming, existing code)
- Calls `self.mor_rpc.send_streaming()` for the prompt
- Returns an async stream of decrypted chunks instead of a single JSON value
- Handles the ECIES retry path (existing retry logic at line 184+)

### 4. `src/inference/stream.rs` — Real streaming

Currently simulates streaming:
```rust
// line 137-138: "Note: MOR RPC may not support true streaming"
let response_json = provider_client.initiate_and_prompt(...).await?;
// chop into chunks and yield
```

Replace with:
```rust
let chunk_stream = provider_client.initiate_and_prompt_streaming(...).await?;
// yield each chunk as it arrives from TCP
```

The existing chunk structure (`ChatChunk`, `ChunkChoice`, `ChunkDelta`) is correct and can stay.

### 5. `src/inference/chat.rs` — Non-streaming path (no change)

The non-streaming path (`stream=false`) should continue to use the existing `send_with_context()` → single blob response. No changes needed here.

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

## Estimated Scope

- `tcp.rs`: ~150 lines new streaming read function
- `prompt.rs`: ~80 lines new streaming prompt method
- `stream.rs`: ~50 lines to replace fake streaming with real pass-through
- Testing: manual against DRM3 pnode (which supports streaming via Lumerin Node v7.1.0)
- Total: ~300 lines of new code, ~100 lines of replaced code
