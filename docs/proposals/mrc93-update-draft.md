# MRC93 Update Draft — Additional Findings

> **Status: draft.** Supplementary findings collected for a proposed MRC93
> update. These are proposals to the Morpheus project, not descriptions of
> shipped Pistachio behavior.

Additional evidence for MRC93 based on:
- Throughput audit across 354 requests, 2 providers, 3 test phases (May 29–30, 2026)
- DRM3 provider node isolation test (179/179 at 100% up to 8,000 max output tokens)
- Ecosystem-wide audit of max_tokens defaults across all Morpheus clients
- Proxy-router source analysis (streaming, capacity, error handling)

---

## Finding: Output Token Ceiling is Provider-Specific, Not Protocol

**Evidence:** 354 requests across 3 test phases.

The existing provider (0xb399e, provider.mor.org:3333) becomes unresponsive above ~920 output tokens. DRM3 stood up its own Morpheus provider node (Lumerin Node v7.1.0, Venice AI backend) and ran the identical benchmark:

| Max Output Tokens | Existing Provider | DRM3 Provider |
|---|---|---|
| 250 | 100% (73/73) | 100% (48/48) |
| 500 | 97% (48/49) | 100% (34/34) |
| 750 | 90% (18/20) | 100% (23/23) |
| 1,000 | 0–80% | 100% (19/19) |
| 1,500 | 6–83% | 100% (16/16) |
| 4,000 | — | 100% (14/14) |
| 8,000 | — | 100% (25/25) |

Same client (Pistachio v0.28.3), same protocol (MOR RPC over TCP), same model names. The protocol handles 8,000 max output tokens with zero failures when the backend is properly configured.

**Strengthens:** Proposal VI (Provider Output Capability Advertisement). Consumers cannot determine output limits before staking.

---

## Finding: No Morpheus Client Sends Default max_tokens

**Evidence:** Source code audit of all Morpheus clients.

| Client | max_tokens | Notes |
|---|---|---|
| Lumerin Desktop UI | None | `Chat.tsx`: `{stream: true, messages: [...]}` |
| API Gateway | None (passthrough) | `ChatCompletionRequest.max_tokens = None` |
| morpheus-chatbot | None | `streamText()` has no maxTokens param |
| MoRAgents | None (main path) | Only internal tool calls set values |
| EverClaw/MorpheusSkill | None (P2P) | Proxy passes body unchanged |
| Claude adapter (pnode) | 1024 (hardcoded) | `claudeai.go:103` — only place in the stack |

When max_tokens is omitted, output length depends on the LLM backend's own default: Ollama defaults to 128 tokens, vLLM to 16, Venice to 2,000–4,000. Same prompt, same model, same protocol — different output length depending on which backend the provider runs.

**Strengthens:** Proposal VII (Default max_tokens in the Protocol Stack). The current behavior is undefined, not by design.

---

## Finding: Six Additional RPC Methods

The proxy-router implements nine TCP methods total. The session lifecycle uses three. The remaining six cover agent tooling, audio streaming, and health probing:

| Method | Purpose |
|--------|---------|
| `network.ping` | Health probe — returns provider software version |
| `agent.get_tools` | Discover agent tool capabilities for a session |
| `agent.call_tool` | Invoke provider-hosted agent tools |
| `session.prompt.stream.start` | Initiate chunked audio file upload |
| `session.prompt.stream.chunk` | Upload audio chunks (ordered, base64) |
| `session.prompt.stream.end` | Trigger inference on uploaded audio |

Agent tooling and audio streaming are material capabilities that differentiate providers. A consumer implementing against the session lifecycle alone cannot discover or use them.

**Strengthens:** Proposal II (Protocol Specification), Proposal III (Reference Test Suite)

---

## Finding: Formal Error Constants Exist (used inconsistently)

`morrpcmessage/mor_rpc.go` defines four named constants:

| Constant | Value |
|----------|-------|
| `AuthError` | `"Failed to authenticate signature"` |
| `OutOfCapacityError` | `"Provider at capacity"` |
| `SessionClosedError` | `"Session is closed"` |
| `SpendLimitError` | `"Over spend limit"` |

The actual error paths in `proxy_receiver.go:422-425` bypass these and return ad-hoc strings (`"no capacity"`, `"failed to get session"`, `"failed to prompt"`). The error vocabulary exists in source but is not applied consistently at the call sites.

**Strengthens:** Proposal IV (Provider Response Standard). The infrastructure for structured errors partially exists — it needs enforcement.

---

## Finding: Session Report Contains Performance Metrics

Found in `abi.go` (`sessionReportAbi`). The `session.report` close receipt ABI-encodes:

```
(bytes32 sessionId, uint256 chainId, uint128 timestamp, uint32 tpsScaled1000, uint32 ttftMs, uint32 inputTokens, uint32 outputTokens)
```

- **tpsScaled1000**: Average tokens/second × 1000 across all prompts in the session
- **ttftMs**: Average time-to-first-token in milliseconds
- **inputTokens / outputTokens**: Cumulative token counts

These metrics are submitted on-chain as part of the close transaction. They represent per-session quality data signed by the provider. No consumer API exists to read them back from chain, aggregate them, or use them for provider quality scoring.

**Strengthens:** Proposal V (Provider Quality and Accountability). The raw data for provider quality scoring is already being written to chain — it just isn't being read or surfaced.

---

## Finding: Capacity Policy Has a Silent Eviction Mode

Found in `capacity_manager.go:72-110`. The `idle_timeout` policy counts only sessions with activity in the last 15 minutes. A session idle for >15 minutes no longer counts against `ConcurrentSlots`. The provider can then accept a new `session.request` for the same model slot. Old activities are pruned after 60 minutes.

The idle consumer is not notified. Their next prompt may race against the new holder's semaphore. The consumer's "lock" (their staked session) can be silently demoted without notification — the session still exists on-chain, the consumer still holds MOR, but the provider no longer guarantees their slot.

**Strengthens:** Proposal II (protocol spec should document lock semantics), Proposal V (consumers need visibility into capacity policy).

---

## Finding: Streaming Over TCP is Implemented but Not Universal

The MOR RPC protocol supports per-token streaming over TCP. Each chunk from the LLM backend is individually encrypted (ECIES), signed (ECDSA), wrapped in a JSON-RPC message, and sent over the persistent TCP connection. The Go proxy-router implements this end-to-end.

However:
- The consumer-side timeout (`CNODE_PNODE_TIMEOUT=90s`) resets after the first chunk arrives — subsequent tokens can flow indefinitely
- The LLM-side timeout (`LLM_TIMEOUT=240s`) applies to the total generation time, not per-token
- Consumers that implement request-response (not streaming) TCP reads experience higher timeout rates at high output token levels because they wait for the full response

This is undocumented. A consumer implementing from the protocol's TCP interface must know to read streaming JSON-RPC responses in a loop, handle per-chunk decryption, and process `[DONE]` control messages. None of this is specified.

**Strengthens:** Proposal II (Protocol Specification must document streaming behavior).

---

## Finding: EverClaw Falls Back to API Gateway After 3 Failures

EverClaw (the primary Morpheus skill/agent platform) has a built-in fallback: after 3 consecutive P2P inference failures, it switches from direct TCP to the Morpheus API Gateway (`api.mor.org/api/v1`) for 6 hours. New users go directly to the gateway and never touch P2P at all.

This means the "works fine" claim for Morpheus inference is partly because the most-used consumer client silently stops using the decentralized protocol after a few failures. The gateway uses HTTPS and may route to different providers. The decentralized TCP path and the centralized gateway path produce different reliability profiles, but this is invisible to users.

**Strengthens:** Proposal V (Provider Quality). If the primary consumer client auto-falls-back to centralized infrastructure after 3 failures, the decentralized path's reliability issues are being masked, not solved.

---

## DRM3 Provider Node as Evidence

DRM3 operates a Morpheus provider node (`0x07863577F487F04339c92711C2124390E9df6345`) as independent verification:

- Morpheus Lumerin Node v7.1.0 (Docker, GHCR latest)
- Venice AI API backend
- 5 models registered on-chain with bids
- 179 requests, 179 successes, 0 failures across 250–8,000 max output tokens
- On-chain session transaction hashes available for verification

This provider exists specifically to prove that the protocol works when the backend is properly configured. It is available for reference in the MRC and can be used by the Morpheus team to validate findings.
