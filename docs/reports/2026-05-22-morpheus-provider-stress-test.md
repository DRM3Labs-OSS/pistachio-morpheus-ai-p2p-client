# Morpheus Provider Inference Report — 2026-05-22

> Historical report. A point-in-time measurement of live Morpheus providers on
> 2026-05-22, kept for the protocol-level observations it documents. Network
> state has changed since.

## Summary

We ran sustained inference through the Morpheus network over a 10-hour window on 2026-05-22. The proxy-router source (`Morpheus-Lumerin-Node/proxy-router`) documents a configurable provider architecture with per-model capacity, timeout tuning, and retry behavior. The observed provider behavior is inconsistent with the documented defaults and suggests either misconfiguration or an undocumented failure mode in the provider's backend routing layer.

This report maps observed failures to specific proxy-router configuration parameters and proposes concrete resolutions.

---

## Issue 1: Provider silent hang on inference requests

### What the code says

The proxy-router's inference path (`proxy_sender.go:647`, `SendPromptV2`) has three timeout layers:

| Parameter | Default | Controls |
|-----------|---------|----------|
| `CNODE_PNODE_TIMEOUT` | 90s | Per-read deadline on TCP socket to provider |
| `CNODE_PNODE_MAX_RETRIES` | 3 | Retry count on read timeout |
| `LLM_TIMEOUT` | 240s | HTTP context timeout from proxy-router to its local LLM backend |

When a consumer sends `session.prompt`, the proxy-router:
1. Dials the provider TCP (3s hardcoded timeout)
2. Writes the signed prompt payload
3. Sets a 90s read deadline on the socket (`proxy_sender.go:796`)
4. On timeout, checks provider availability via a fresh TCP dial
5. If provider alive, retries up to `CNODE_PNODE_MAX_RETRIES` times

Once the first response byte arrives, the read deadline is cleared (`SetReadDeadline(time.Time{})` at line 873) and streaming continues indefinitely.

### What we observed

The provider at `provider.mor.org:3333`:
- Accepts TCP connections (3s dial succeeds)
- Completes `session.request` handshake (pubkey exchange, 70–145ms)
- Accepts `session.prompt` payload (write completes in <1ms)
- **Produces zero response bytes.** No data, no RST, no FIN.

The consumer's 90s read deadline fires. The retry logic dials the provider again — succeeds (provider is "alive"). Retries the read. Same result: zero bytes. This repeats for `CNODE_PNODE_MAX_RETRIES` (3) attempts = 270s of silence per request.

### What this means

The proxy-router's availability check (`checkProviderAvailability`) only verifies TCP reachability — it does not verify that the LLM backend behind the proxy-router is responsive. The provider's proxy-router process is running and accepting connections, but its backend (configured via `models-config.json` → `apiUrl`) is either:

1. **Unresponsive** — the LLM backend has crashed or is overloaded, and the `LLM_TIMEOUT` (240s) has not yet fired on the proxy-router side
2. **Queuing silently** — the `session_semaphore` (`session_semaphore.go`) serializes requests per session (weight-1 semaphore), but if the backend is blocked on a prior request, subsequent requests queue behind it with no backpressure signal to the consumer
3. **Capacity exhausted** — `concurrentSlots` in the model config may be reached, but the proxy-router's capacity manager returns a rejection only at session open time, not at prompt time

### Resolution

**R1.** The proxy-router should return an error response (not silence) when the LLM backend does not produce a first token within `LLM_TIMEOUT`. Currently, the 240s timeout is applied as an HTTP context timeout (`openai.go:54`) on the proxy-router → backend leg, but the consumer-facing TCP socket has no corresponding deadline. If the backend hangs, the consumer sees silence until its own timeout fires.

**R2.** `checkProviderAvailability` should send a lightweight health probe to the LLM backend, not just a TCP dial. A provider that accepts TCP but cannot serve inference is indistinguishable from a dead provider to the consumer.

**R3.** The proxy-router should emit a structured error on the consumer TCP socket when capacity is exhausted at prompt time, not only at session open. The capacity manager (`capacity_manager.go`) checks `activeSessions >= concurrentSlots` but this check happens during session negotiation, not during inference. A session can be open and valid while all backend slots are occupied.

---

## Issue 2: No consumer-visible capacity signal

### What the code says

The proxy-router supports two capacity policies (`capacity_manager.go`):

- **`simple`**: blocks if `activeSessions >= concurrentSlots`
- **`idle_timeout`**: same, but considers sessions inactive after 15 minutes of no activity

`concurrentSlots` is configured per model in `models-config.json`. Setting it to 0 means unlimited.

The `session_semaphore` (`session_semaphore.go`) enforces strictly 1 concurrent request per session (weight-1 `semaphore.Weighted`). If a second request arrives on the same session while one is in-flight, it blocks on `Acquire()` until the first completes.

### What we observed

With 14 staked sessions across 2 models (7 kimi-k2.6, 7 glm-5.1-non-thinking), we sent 12 concurrent requests. The provider accepted all TCP connections and all session handshakes. No capacity rejection was returned. All 12 requests then hung silently.

### What this means

The consumer has no way to determine:
- How many `concurrentSlots` the provider has configured per model
- Whether the current request is actively being processed or queued behind the session semaphore
- Whether the provider's backend can actually serve the models it has registered bids for

The MOR RPC protocol has no capacity discovery method. A consumer can only learn about provider capacity by sending requests and observing whether they succeed.

### Resolution

**R4.** Add a capacity field to the `session.request` response. The provider already returns its pubkey and approval in the handshake — it could also return `available_slots` or `queue_depth` so consumers can make informed routing decisions.

**R5.** The proxy-router should reject `session.prompt` with a structured error when the session semaphore is contended and the queue depth exceeds a configurable threshold, rather than queuing silently.

---

## Issue 3: Prompt size behavior undocumented

### What the code says

The proxy-router imposes no explicit prompt size limit. The `session.prompt` payload is a signed JSON-RPC message containing the chat completion request. The proxy-router decrypts it (ECIES), validates the signature, extracts the chat request, and forwards it to the backend via the appropriate adapter (`openai.go`, `claudeai.go`).

The LiteLLM/OpenAI adapter (`openai.go:51`) forwards the entire request body to the backend URL. The only size-related constraint is the backend model's context window.

### What we observed

| Prompt size | Behavior |
|-------------|----------|
| < 200 chars | 1.6s response, 100% success (when provider healthy) |
| 500–6,000 chars | Silent hang, zero responses |

This is not a gradual degradation. There is a hard cutoff somewhere between 200 and 500 chars where the provider stops responding entirely.

### What this means

The backend behind the proxy-router likely has:
- A request body size limit that causes silent rejection (no error returned)
- A context window smaller than the registered model's advertised capacity
- Or a memory/GPU constraint that causes the inference process to hang when the prompt exceeds available VRAM

None of these constraints are visible to the consumer. The proxy-router's model config (`models-config.json`) does not expose context limits, and the MOR RPC protocol has no field for max prompt size.

### Resolution

**R6.** Providers should declare `maxPromptTokens` or `maxContextLength` per model in their bid metadata or in the `session.request` handshake response. Consumers should not have to discover context limits empirically.

**R7.** The proxy-router should validate prompt size against the model's known context limit before forwarding to the backend, and return a structured error (`prompt_too_large`) with the limit, rather than forwarding an oversized prompt to a backend that will silently fail.

---

## Issue 4: Single provider, no failover path

### What the code says

The proxy-router supports a failover mechanism (`proxy_sender.go`, `handleFailover`). If `SendPromptV2` fails and the session has `FailoverEnabled()`, the proxy-router opens a new session on a different provider and retries. This is a consumer-side mechanism — the consumer's proxy-router instance handles failover.

### What we observed

There is one active provider on the network. The `getActiveProviders()` contract call returns 10 addresses, but only `0xb399e` at `provider.mor.org:3333` has a reachable endpoint. Failover has nowhere to fail over to.

### Resolution

**R8.** This is a network growth issue, not a code issue. However, the contract should distinguish between "registered provider" and "provider with verified inference capacity." A provider that registers bids but does not serve inference creates false capacity signals for consumers.

---

## Test Data

### Environment

| Component | Detail |
|-----------|--------|
| Provider | provider.mor.org:3333 (0xb399e) |
| Models | kimi-k2.6, glm-5.1-non-thinking |
| Sessions | 14 staked (30 MOR each, ~2h duration) |
| Consumer | Pistachio v0.23.13, Fly.io iad region |
| Protocol | MOR RPC over TCP (session.request → session.prompt) |

### Short prompts — healthy window (12:07–12:15 UTC)

| Model | Reqs | Success | p50 | p95 | tok/min |
|-------|------|---------|-----|-----|---------|
| kimi-k2.6 | 26 | 100% | 1.6s | 6.2s | 5,504 |
| glm-5.1-non-thinking | 22 | 100% | 2.4s | 4.7s | 1,298 |

### Production prompts — all attempts

956 inference attempts over 10 hours. Zero successes on prompts >200 chars. Provider transitioned from responsive (short prompts) to fully unresponsive (including `session.request` handshake) over ~75 minutes of sustained load.

### Provider availability

| Window (UTC) | Duration | State |
|--------------|----------|-------|
| 12:07–12:15 | 8 min | Healthy (short prompts only) |
| 12:15–13:28 | 73 min | Degraded (accepts TCP, no inference response) |
| 13:28+ | ongoing | Dead (session.request handshake hangs) |
