# Known Provider Limitations

Observed behavior from Morpheus network providers. Updated as we discover new constraints.

Last updated: 2026-05-30.

## Architecture Context

A Morpheus "provider" is three layers:

1. **On-chain wallet** — registers bids (model + price). Just accounting.
2. **Proxy-router** (Go, `morpheus-lumerin-node`) — TCP listener, handles session.request/prompt/report. Has `ConcurrentSlots` per bid. This is where capacity gating happens.
3. **Backend** — whatever the proxy points at (local GPU, vLLM, Venice API, etc.). This is where actual inference throughput and token limits live.

## Morpheus Protocol Limitations

These apply to ALL providers on the Morpheus network, not just a specific one.

### Streaming over TCP exists but is per-token encrypted

The MOR RPC protocol DOES support token-by-token streaming over TCP. Each chunk from the LLM backend is individually encrypted (ECIES), signed (ECDSA), wrapped in a JSON-RPC message, and sent over the persistent TCP connection. The consumer side reads JSON-RPC responses in a loop until a `[DONE]` control message.

- **The Go proxy-router implements this end-to-end.** When `stream=true`, the provider's pnode reads SSE chunks from the LLM backend and sends each as a separate encrypted+signed TCP message.
- **Pistachio does NOT implement streaming TCP reads.** Pistachio reads the full TCP response as one JSON blob (request-response). This means Pistachio waits for the entire response before returning anything to the HTTP client. Streaming is simulated by chunking the completed response.
- **Impact on timeouts:** Pistachio's 120s TCP read timeout fires if the provider takes longer than 120s to generate the full response. With streaming TCP reads, the first token would arrive in 1-2s and reset the deadline. This is a significant disadvantage for long outputs — responses that would succeed with streaming timeout under Pistachio's current implementation.
- **Implication:** Implementing streaming TCP reads in Pistachio could significantly improve success rates at higher output token levels, because the consumer-side timeout would only apply to time-to-first-token instead of total generation time.

### No provider capability advertisement

The on-chain marketplace advertises models and prices, but does NOT expose:
- Maximum output token capacity per model
- Concurrent inference capacity (ConcurrentSlots is pnode config, not on-chain)
- Backend hardware specs or inference engine type
- Actual availability or health status

Consumers discover provider limits only through failure.

### Session semaphore — 1 concurrent request per session

The provider's proxy-router enforces exactly 1 concurrent request per session. If a prior request is still processing (or timed out but the semaphore hasn't released), subsequent requests on that session return 429 instantly. This cascades: one timeout can block an entire lane for minutes.

### Chat context forwarding inflates prompts

`PROXY_FORWARD_CHAT_CONTEXT=true` (default on the proxy-router) prepends full message history to each prompt. Multi-turn conversations silently grow the prompt token count, which:
- Increases latency (more input to process)
- May push total tokens above the backend's context window
- Is invisible to the consumer — you sent 100 tokens but the provider sees 5,000

## provider.mor.org:3333

**Address:** `0xb399e0009784bf0eb871e946643c92dc1055e362`
**IP:** 3.149.92.95 (AWS)
**Status:** Only consistently active provider on the Morpheus marketplace as of May 2026.

### Output token ceiling (~920 tokens)

- **Observed:** Provider becomes unresponsive when generating responses above ~920 completion tokens
- **Evidence:** 354 requests across 3 test phases over May 29-30, 2026 (Pistachio v0.27.2 and v0.28.3)
  - 250 max output tokens: 100% success (73/73)
  - 500 max output tokens: 97% success (48/49)
  - 750 max output tokens: 90% success (18/20)
  - 1,000 max output tokens: 0-80% (model-dependent, intermittent)
  - 1,500 max output tokens: 6-83% (only qwen3-next-80b and MiniMax-M2.7 break through)
- **Failure mode:** Provider stops responding (timeout), NOT truncation. Every successful response completes with `finish_reason: stop` or `length`. Failures are 90-second timeouts followed by cascading 429s.
- **NOT a protocol or client issue:** DRM3 stood up its own Morpheus provider node backed by Venice AI and ran the identical benchmark: 179 requests, 179 successes, 0 failures, up to 8,000 max output tokens. Same Pistachio client, same Morpheus TCP protocol, same model names.
- **Likely cause:** Backend inference engine `max_new_tokens` or equivalent configuration, or GPU memory pressure across 51 registered models with 100+ active sessions.
- **Impact:** Any Morpheus consumer (Pistachio, gateway API, Hermes agents, OpenClaw) hitting this provider with requests that generate >920 output tokens will experience timeouts.

### Provider instability under concurrent load

- **Observed:** Provider goes through cycles of unresponsiveness lasting 2-5 minutes, affecting all models and all token levels simultaneously
- **Evidence:** In sequential ramp-up tests, 0% success at 750 output tokens followed by 72% at 1,000 output tokens — the provider recovered mid-sequence. The pattern is non-monotonic: higher token levels sometimes succeed when lower ones fail.
- **Full canary (20 models):** 4% overall success (11/250). Provider cannot serve 20 concurrent inference requests.
- **Working range:** 4-6 concurrent models with 1 lane each. More than that saturates the backend.
- **DeepSeek V4 Pro specifically:** Cannot sustain any benchmark load. Trivial one-off requests succeed, sustained prompts cause immediate timeout. Likely the heaviest model on the backend GPU.

### Models served

As of 2026-05-30, this provider bids on 51 models. All behind the same endpoint. Unknown whether they share GPU resources. The provider uses Venice-branded model names (venice-uncensored, etc.) suggesting Venice AI as the LLM backend.

## 5.161.177.217:3333

**Address:** `0x08c67d3b257778...`

### Models served

DeepSeek-V3.2, GLM-5, GLM-5.1, Kimi-K2.5

### Status

Not yet tested under sustained load. Different provider from provider.mor.org — independent capacity.

## DRM3 Provider (0x0786...6345)

**Endpoint:** DRM3-operated, not public
**Software:** Morpheus Lumerin Node v7.1.0 (Docker, GHCR latest)
**Backend:** Venice AI API (direct)

### Test results (May 30, 2026)

- 179 requests, 179 successes, 0 failures across 250-8,000 max output tokens
- Maximum observed output: 2,851 completion tokens (glm-4.7, Venice generates long responses)
- 4 models tested: venice-uncensored, mistral-31-24b, glm-4.7, qwen3-next-80b
- Proves the Morpheus protocol and Pistachio client handle high token counts correctly

## Deployment: Single Instance Only

Pistachio must run as a single instance. The operation registry, session pool, and lane manager are in-memory. Multiple instances behind a load balancer cause split-brain.

- **Fly.io:** `fly scale count 1`
- **Docker Compose:** do not set `replicas > 1`
- **Any platform:** one container, one process

## What Pistachio Tracks

As of v0.28.3:

1. **Per-request error classification** — timeout, 429 session_busy, 500 provider error (in benchmark JSON output)
2. **Per-model success rate and latency** — tracked in benchmark runs, model health page, and canary tests
3. **Prompt tokens vs completion tokens** — reported separately in benchmark output and reports

### Future work

1. **Default max_tokens safety cap** — if the user doesn't set max_tokens, default to 500 (tested safe range) instead of passing None to the provider
2. **Per-provider max observed output tokens** — learn the provider's actual ceiling from inference history
3. **Provider health scoring** — feed success rate and latency into auto-staker to prefer healthier providers
4. **ConcurrentSlots discovery** — if the proxy-router exposes this, read it before staking
