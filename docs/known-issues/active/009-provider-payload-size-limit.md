# 009: Provider Signature Verification Fails on Large Prompts (JSON Re-serialization Bug)

**Status:** Active — provider-side bug, no workaround  
**Severity:** High — effectively limits all models to ~1000 token context  
**Affects:** All providers running the Morpheus Go proxy-router  
**Discovered:** 2026-05-06  
**Reporter:** DRM3 Labs (Pistachio client)

## Summary

The Morpheus proxy-router's `VerifySignature` function deserializes the incoming JSON params into a Go struct, then **re-serializes** it with `json.Marshal` to compute the verification hash. Go's `json.Marshal` and the client's JSON serializer (Rust `serde_json`, or any non-Go client) produce different byte sequences for the same data — different unicode escaping, field ordering, and number formatting. The hash of the re-serialized bytes doesn't match the client's signature over the original bytes. The provider returns "invalid signature."

The failure probability increases with payload size. Short prompts (~100 chars, pure ASCII) happen to survive because both serializers produce identical output. Prompts above ~3.5KB almost always diverge on at least one character escape, causing 100% signature failure.

This limits the effective context window of every model on the network to approximately 800–1000 tokens regardless of the model's actual capability (most support 128K+).

## Reproduction

### 1. Open a session (any model, any provider running proxy-router)

```bash
pistachio session open kimi-k2.5 --stake 10
```

### 2. Send a prompt under 3.5KB — succeeds

```bash
curl -X POST http://localhost:19377/inference/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "kimi-k2.5",
    "messages": [{"role": "user", "content": "What is 2+2?"}],
    "max_tokens": 500
  }'
# Response: {"choices": [{"message": {"content": "4"}}], ...}
```

### 3. Send a prompt over ~3.5KB — fails with "invalid signature"

```bash
curl -X POST http://localhost:19377/inference/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "kimi-k2.5",
    "messages": [{"role": "user", "content": "Write a detailed technical architecture document for a real-time collaborative editing system supporting 1000 concurrent users per document. Cover CRDT vs OT selection with justification, the WebSocket message protocol including cursor position broadcasting, conflict resolution for simultaneous character-level edits, offline editing with sync-on-reconnect, version history with point-in-time rollback, database schema for document storage and operation logs, and a scaling strategy for 10 million documents. Include specific technology choices and their tradeoffs. This prompt intentionally exceeds the provider buffer to demonstrate the payload size limit."}],
    "max_tokens": 500
  }'
# Response: {"error": {"message": "invalid signature", ...}}
```

## Root Cause Analysis

The bug is a **JSON serialization mismatch** between the signing client and the verification code. The provider deserializes the incoming JSON into a Go struct, then re-serializes it to verify the signature. Go's `json.Marshal` and Rust's `serde_json` produce different byte sequences for the same logical data — different field ordering, different unicode escaping, different number formatting. The larger the payload, the more opportunities for divergence.

### Client side (Pistachio, Rust)

**File:** `src/morrpc/signing.rs`, line 82-89

```rust
pub(crate) fn sign(&self, params: &impl Serialize) -> Result<String> {
    let json = serde_json::to_vec(params)?;    // ← serialize to bytes
    let mut hasher = Keccak256::new();
    hasher.update(&json);                       // ← hash THESE bytes
    let hash: [u8; 32] = hasher.finalize().into();
    // ECDSA sign the hash
}
```

The client signs `Keccak256(serde_json::to_vec(params))`.

### Provider side (Morpheus proxy-router, Go)

**File:** `proxy-router/internal/proxyapi/morrpcmessage/mor_rpc.go`, line 611-618

```go
func (m *MORRPCMessage) VerifySignature(params any, signature lib.HexString,
    publicKey lib.HexString, sourceLog lib.ILogger) bool {
    paramsBytes, err := json.Marshal(params)    // ← RE-serialize from Go struct
    if err != nil {
        sourceLog.Error("Error marshalling params", err)
        return false
    }
    return lib.VerifySignature(paramsBytes, signature, publicKey)
}
```

**File:** `proxy-router/internal/proxyapi/morrpcmessage/mor_rpc.go`, line 637-652

```go
func (m *MORRPCMessage) generateSignature(params any,
    privateKeyHex lib.HexString) (lib.HexString, error) {
    result, err := json.Marshal(params)         // ← serialize to bytes
    hash := crypto.Keccak256Hash(result)        // ← hash THESE bytes
    signature, err := crypto.Sign(hash.Bytes(), privateKey)
}
```

The provider verifies `Keccak256(json.Marshal(deserializedStruct))` against our signature over `Keccak256(serde_json::to_vec(originalStruct))`.

### Why the bytes differ

The `SessionPromptReq` struct (`request.go`, line 54-59):

```go
type SessionPromptReq struct {
    Signature lib.HexString `json:"signature,omitempty"`
    SessionID common.Hash   `json:"sessionid"`
    Message   string        `json:"message"`
    Timestamp uint64        `json:"timestamp"`
}
```

When Go deserializes our JSON into this struct then re-marshals it:

1. `common.Hash` re-serializes with Go's hex encoding (may differ from input)
2. `string` containing the prompt JSON — Go's `json.Marshal` escapes unicode characters differently than Rust's `serde_json` (e.g. `&` vs `&`, `<` vs `<`)
3. Field ordering is determined by Go struct order, not our original JSON key order
4. Numeric formatting of `uint64` may differ

Short prompts (~100 chars) produce identical bytes because they contain only ASCII alphanumeric characters with no escaping differences. Long prompts with punctuation, code samples, or unicode trigger escaping divergence.

### The fix

The provider should verify the signature over the **original bytes received**, not re-serialized bytes:

```go
// WRONG (current): deserialize → re-serialize → hash → verify
func VerifySignature(params any, ...) bool {
    paramsBytes, _ := json.Marshal(params)       // re-serialized, different bytes
    return lib.VerifySignature(paramsBytes, ...)
}

// CORRECT: hash the original bytes the client signed
func VerifySignature(originalParamsJSON []byte, ...) bool {
    return lib.VerifySignature(originalParamsJSON, ...) // same bytes client signed
}
```

The `getMessage` function (`tcphandlers/tcp.go`, line 86-96) already reads the full message via `json.NewDecoder`. The raw params JSON string is available in `RPCMessage.Params` before deserialization — it should be passed through to `VerifySignature` instead of re-marshaling the deserialized struct.

## Impact

| Metric | Value |
|--------|-------|
| Effective context | ~800–1000 tokens (~3.5KB JSON including message envelope) |
| Theoretical context | 128K+ tokens (model capability) |
| Utilization | <1% of model capacity |
| Affected models | All models on all proxy-router providers |
| Affected operations | `session.prompt` only (session.request and session.report are small) |

### Real-world consequences

- Multi-turn conversations truncated after 2–3 exchanges
- Code review, document analysis, and summarization tasks impossible
- RAG pipelines cannot inject context
- The network advertises 128K context models but delivers ~1K effective context
- Clients must silently truncate user input to avoid opaque "invalid signature" errors

## Suggested Fix

In the proxy-router Go code (`proxy-router/internal/proxyapi/`), the TCP read buffer should either:

1. **Read until newline** — the protocol is newline-delimited, so read in a loop until `\n` is found, accumulating into a dynamically-sized buffer
2. **Use `bufio.Scanner` with a larger buffer** — `scanner.Buffer(buf, maxSize)` with maxSize set to at least 1MB
3. **Stream the hash** — instead of reading the full payload into memory then hashing, hash incrementally as bytes arrive

Option 1 is the simplest and matches the protocol spec. The current implementation likely uses a fixed `make([]byte, 4096)` read buffer.

## Workaround (Pistachio)

Pistachio detects the "invalid signature" error after a large payload and reclassifies it as `payload_too_large` with a user-friendly message. The failover loop retries on other sessions, but if all providers run the same proxy-router, all attempts fail identically.

There is no client-side workaround that preserves full context. Truncating prompts to fit the buffer defeats the purpose of large-context models.

## Provider Versions Tested

| Provider | Address | Endpoint | Buffer Limit |
|----------|---------|----------|-------------|
| 0xb399e0009784... | provider.mor.org:3333 | ~3.5KB |
| (all others using proxy-router) | various:3333 | ~3.5KB (assumed) |

## References

- Pistachio source: `src/inference/chat.rs` lines 648–664 (detection and reclassification)
- Pistachio source: `src/morrpc/protocol.rs` lines 10–44 (prompt signing and send)
- Morpheus proxy-router: `proxy-router/internal/proxyapi/morrpcmessage/` (signature verification)
- Pistachio canary test data: 100% failure rate on prompts >3.5KB across 49 models (2026-05-06 run)
