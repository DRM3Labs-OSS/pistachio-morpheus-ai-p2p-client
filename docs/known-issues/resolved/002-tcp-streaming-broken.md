# KI-002: MOR RPC Streaming Over TCP Is Broken

**Status:** RESOLVED — root cause fixed in v0.13.1 (ECIES HMAC IV). Non-streaming mode kept for compatibility.
**Severity:** High
**First observed:** ~2026-02

## Symptoms

1. SSE streaming chat requests fail or return garbled/encrypted chunks
2. Provider sends ECIES-encrypted response chunks that cannot be decrypted by the SDK
3. Non-streaming requests to the same provider/model work fine

## Observed Facts

- The MOR RPC protocol uses a separate TCP connection per request
- Streaming responses are sent as multiple encrypted chunks over the TCP connection
- The ECIES session key exchange appears to fail or produce mismatched keys for streaming
- Non-streaming requests send a single complete response and work reliably
- The SDK was switched to non-streaming mode (`stream: false`) as a workaround
- This affects all providers, not a single provider issue

## Workaround

Chat completions use `stream: false` (non-streaming). The full response is returned in one piece. This means:
- No token-by-token display in the UI
- The user sees a loading state until the full response arrives
- Longer perceived latency on long responses

## What We Don't Know

- Whether this is a Morpheus protocol bug, a provider implementation bug, or an SDK key exchange bug
- Whether any Morpheus SDK (Go/Lumerin) has working streaming
- The exact failure point in the ECIES encryption/decryption chain for streaming chunks
