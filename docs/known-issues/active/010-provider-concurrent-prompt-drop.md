# KI-010: Provider Concurrent Prompt Capacity Is Unknown and Unguarded

**Status:** active
**Severity:** high (concurrent API requests hang until the read timeout instead of failing fast)
**First observed:** 2026-05-22
**Affects:** Any consumer sending concurrent `session.prompt` requests to the same provider

## The Problem in One Sentence

We have no way to know how many concurrent prompts a provider can actually handle, we don't track how many we have in-flight, and we don't guard against exceeding the limit — so excess requests hang for 90 seconds and then retry into the same wall.

## What We Know For Certain

1. **Sessions/lanes are a payment construct, not a capacity guarantee.** Opening 7 sessions means you staked 7x MOR. It does NOT mean the provider can handle 7 concurrent inference requests. The on-chain session count tells you nothing about GPU capacity.

2. **The proxy-router code has no global concurrency limit.** Per-session semaphore (weight=1), unlimited goroutines, no per-wallet limit, no per-consumer limit, no stake-based priority. The proxy-router is a passthrough. (Source: `morpheus-oss/lib/Morpheus-Lumerin-Node/proxy-router/`)

3. **The bottleneck is the backend LLM service behind the proxy-router.** The proxy-router forwards prompts to a backend via HTTP (`openai.go:77` → `client.Do(req)`). This backend could be Venice AI, Ollama, vLLM, llama.cpp, or any OpenAI-compatible API. Its concurrency limit depends on the provider operator's infrastructure.

4. **When the backend is at capacity, the proxy-router goroutine blocks indefinitely in `client.Do(req)`.** There is an optional `LLM_TIMEOUT` env var that adds a context timeout, but if the provider operator didn't set it, there is no timeout. The goroutine hangs. The TCP connection stays open. No response is sent. Our TCP read timeout (120s, `src/morrpc/tcp/send.rs`) eventually fires.

5. **The model name in responses (`venice-kimi-k26`) confirms the current provider proxies to Venice AI.** Venice applies its own rate limits per API key. The provider's concurrent capacity = Venice's rate limit for that key.

## What We Cannot Know

1. **We cannot know a provider's concurrent capacity in advance.** The proxy-router's `ConcurrentSlots` field exists in the provider's local `models-config.json` but is never published — not on-chain, not via any API endpoint, not in the MOR RPC protocol. There is no "query capacity" method.

2. **The capacity is not deterministic.** It depends on the provider's backend, which can change at any time: Venice upgrades their plan, provider switches backends, provider adds GPUs, Venice changes rate limits, time-of-day load variation. The number that works today may not work tomorrow.

3. **Different providers will have different limits.** When more providers come online, each will have its own backend with its own capacity. A provider running 8x A100s can handle more concurrent prompts than one with a Venice free tier key.

4. **Different models on the same provider may have different limits.** A small model (4B params) may allow more concurrent slots than a large model (235B params) on the same GPU.

## What We Observed (2026-05-23)

Provider: `provider.mor.org:3333` (`0xb399e...`)
Test: 4 concurrent `session.prompt` requests, each on a different session ID

| Session | Prompt Sent | Response | Latency |
|---------|-------------|----------|---------|
| `0xfa42c540d9...` | 03:15:24 | 03:15:32 | 6.4s |
| `0xf24b149f6a...` | 03:15:24 | 03:15:32 | 8.3s |
| `0x09899174b0...` | 03:15:25 | never | 90s timeout |
| `0xd65f51d27b...` | 03:15:26 | never | 90s timeout |

All 4 TCP connections established (~14ms). All 4 prompts written (986 bytes each). Provider accepted all 4 but only responded to 2. The other 2 goroutines are stuck in `client.Do(req)` waiting for Venice to respond.

**Observed capacity for this provider + model: 2 concurrent prompts.**

## The Current Failure Mode

1. Pistachio sends N concurrent prompts (N = number of concurrent API requests)
2. Provider responds to M (its actual backend capacity)
3. N-M requests hang for 90 seconds (TCP read timeout)
4. Each timed-out request retries on a different session (5 attempts, same provider)
5. Retries also hang because the provider is still at capacity
6. Total wall time: 90s × attempts = ~4 minutes for an API call that should take 5 seconds
7. 429 is never returned. The caller has no idea what's happening.

## What Pistachio Must Do

**Track in-flight prompts per provider.** We are the ones sending the requests. We know exactly how many are in-flight to each provider address at all times.

**Learn the provider's actual capacity from observed behavior.** Start optimistic (allow up to session count). On timeout: the provider couldn't handle that many — ratchet the observed capacity down. On success: capacity confirmed at that level. This is adaptive discovery, not guessing.

**Return 429 immediately when at observed capacity.** If we have M in-flight to a provider and we've learned its capacity is M, the next request gets an instant HTTP 429 with `Retry-After` header. No 90-second black hole. No retry into the same wall. The caller knows immediately and can retry later or use a different model.

**Never retry to the same provider on timeout.** A prompt timeout means the provider is at capacity, not broken. Retrying on a different session to the same provider is pointless — it hits the same backend LLM. The retry should either wait or fail fast.

## Root Cause Chain

```mermaid
flowchart TD
    a["Venice AI rate limit (2 concurrent per API key)"]
    a --> b["proxy-router goroutine blocks in client.Do(req) (no LLM_TIMEOUT set)"]
    b --> c["TCP connection stays open, no response sent"]
    c --> d["Pistachio waits on the TCP read"]
    d --> e["Pistachio retries on different session, same provider"]
    e --> f["Same result: blocked at Venice"]
    f --> g["Outer timeout fires"]
    g --> h["User sees a multi-minute hang"]
```

## Proxy-Router Code Reference

| File | Lines | What |
|------|-------|------|
| `session_semaphore.go` | 14-58 | Per-session semaphore (weight=1). No global limit. |
| `controller_morrpc.go` | 133-205 | `sessionPrompt()` — validate, semaphore, call AI engine |
| `proxy_receiver.go` | 303-397 | `SessionPrompt()` — get adapter, call backend |
| `proxy_receiver.go` | 360 | `GetAdapter()` with empty sessionID → local model path |
| `openai.go` | 34-96 | `Prompt()` → `client.Do(req)` — blocks if backend is full |
| `openai.go` | 39 | `http.Client{}` — no custom Transport, uses DefaultTransport |
| `openai.go` | 52-55 | `LLM_TIMEOUT` env var → context timeout (if set) |
| `capacity_manager.go` | 29-56 | `ConcurrentSlots` — checked at session.request ONLY, not prompt |
| `config/models_config.go` | 47 | `ConcurrentSlots` field — provider-local config, never published |

## Open Questions for Morpheus Team

1. Why is `ConcurrentSlots` not checked during `session.prompt`? The capacity manager only gates `session.request`. A provider can accept 10 sessions but only handle 2 concurrent prompts.
2. Should providers publish their actual concurrent capacity on-chain or via the protocol? Consumers currently have no way to know.
3. Is `LLM_TIMEOUT` set on `provider.mor.org:3333`? Without it, goroutines block indefinitely when the backend is saturated.
4. What backend does `provider.mor.org:3333` use? Response model name `venice-kimi-k26` suggests Venice AI.
5. Does Venice rate-limit per API key? What is the concurrent request limit?
6. Should the MOR RPC protocol include a `session.capacity` query method?
