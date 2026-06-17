# KI-011: Provider Configuration Is Opaque — Consumers Cannot Know Limits

**Status:** active
**Severity:** high (fundamental protocol gap)
**First observed:** 2026-05-23
**Affects:** All consumers on the Morpheus network

## Summary

Morpheus providers configure critical operational parameters in a local `models-config.json` file that is never published — not on-chain, not via the MOR RPC protocol, not via any API. Consumers have no way to query or discover these limits before hitting them. The result: consumers send requests that exceed unknown limits, get silent failures, and have no way to adapt except by crashing into walls and measuring the bruises.

## What the Provider Configures Locally

From the proxy-router source (`internal/config/models_config.go:42-50`):

```go
type ModelConfig struct {
    ModelName       string            `json:"modelName"`
    ApiType         string            `json:"apiType"`
    ApiURL          string            `json:"apiUrl"`
    ApiKey          string            `json:"apiKey"`
    ConcurrentSlots int               `json:"concurrentSlots"`
    CapacityPolicy  string            `json:"capacityPolicy"`
    Parameters      map[string]string `json:"parameters"`
}
```

Additional env vars (`internal/config/config.go`):

| Config | Source | What It Controls | Published? |
|--------|--------|-----------------|-----------|
| `ConcurrentSlots` | models-config.json | Max sessions accepted per model (checked at session.request only) | **No** |
| `CapacityPolicy` | models-config.json | `"simple"` (count sessions) or `"idle_timeout"` (15-min activity window) | **No** |
| `ApiType` | models-config.json | Backend type: openai, claude, prodia, remote, etc. | **No** |
| `ApiURL` | models-config.json | Backend LLM endpoint URL | **No** |
| `ApiKey` | models-config.json | Backend API key (determines rate limits at Venice, OpenAI, etc.) | **No** |
| `Parameters` | models-config.json | Arbitrary key-value params passed to the adapter | **No** |
| `LLM_TIMEOUT` | env var | Timeout for proxy-router → backend LLM calls. If unset, no timeout. | **No** |
| `PROXY_STORE_CHAT_CONTEXT` | env var | Whether to store conversation history | **No** |
| `PROXY_FORWARD_CHAT_CONTEXT` | env var | Whether to prepend history to prompts | **No** |

## What Consumers Cannot Know

### 1. Concurrent Prompt Capacity

The provider's `ConcurrentSlots` config limits how many sessions it will accept. But this is checked ONLY during `session.request` (session creation), NOT during `session.prompt` (inference). A provider can accept 10 sessions but its backend LLM can only handle 2 concurrent inference requests. The consumer has no way to discover this.

The actual concurrent inference capacity depends on:
- The backend service (Venice, Ollama, vLLM, llama.cpp)
- The provider's API key tier with that service
- The GPU count and memory
- The model size loaded
- Time-of-day load on the backend

None of this is visible to consumers.

### 2. Context Length / Max Tokens

The provider's backend has a maximum context window (e.g., 4K, 8K, 32K, 128K tokens). The consumer has no way to query this. If a consumer sends a prompt that exceeds the backend's context limit:
- The backend may truncate silently
- The backend may return an error
- The proxy-router may pass the error back encrypted (or not)

The consumer discovers the limit only when prompts fail.

### 3. Backend Type and Capabilities

`ApiType` determines which adapter the proxy-router uses (OpenAI, Claude, Prodia, etc.). Different backends have different capabilities:
- Some support streaming, some don't
- Some support tool use, some don't
- Some support vision/multimodal, some don't
- Some have content filters, some don't

The consumer has no way to query what the backend actually supports. The model name on-chain (e.g., "kimi-k2.6") tells you what model, but not what backend is serving it or what its capabilities are.

### 4. Timeout Behavior

If `LLM_TIMEOUT` is not set (env var), there is NO timeout between the proxy-router and its backend. A prompt to a saturated backend blocks the goroutine indefinitely. The consumer's TCP connection stays open with no response until the consumer's own timeout fires (90s in Pistachio).

If `LLM_TIMEOUT` IS set, the proxy-router returns an error after the timeout — but the consumer may not parse it correctly (it arrives as an unencrypted error with `Signature: "0x0"`).

### 5. Rate Limits from Upstream Services

If the provider proxies to Venice AI or OpenAI, those services apply their own rate limits per API key. The provider's rate limit IS Venice's rate limit for that key. This limit:
- Is not published anywhere
- Can change when Venice changes their pricing/plans
- Varies by model (larger models = fewer concurrent slots)
- May have daily/monthly quotas in addition to concurrency limits

## What IS Published On-Chain

| Data | Source | What It Tells You |
|------|--------|-------------------|
| Provider address | ProviderRegistry | Who the provider is |
| Provider endpoint | ProviderRegistry | TCP host:port to connect to |
| Provider stake | ProviderRegistry | How much MOR the provider staked (financial commitment, not capacity) |
| Model bids | Marketplace | Which models the provider offers and at what price per second |
| Model names | ModelRegistry | Human-readable model names |

**None of this tells you the provider's actual inference capacity, context limit, or backend configuration.**

## The Gap

The Morpheus protocol has a session layer (on-chain, verifiable, works correctly) and an inference layer (TCP, provider-controlled, opaque). The session layer lets you stake MOR and open lanes. The inference layer decides whether your prompt actually gets processed. There is no bridge between them — no way for the session layer to reflect the inference layer's actual capacity.

This means:
- A consumer can open 20 sessions (pay for 20 lanes) but only 2 prompts work concurrently
- A consumer can send a 128K token prompt but the backend truncates at 4K
- A consumer can send 100 req/s but the provider's Venice key allows 5/min
- The consumer discovers all of these limits through failure, not through the protocol

## What Should Exist (Protocol Gaps)

1. **Capacity advertisement** — Provider publishes its actual concurrent prompt capacity per model (not just session count). Could be on-chain metadata or a `session.capacity` RPC method.

2. **Context length advertisement** — Provider publishes max context window per model. Could be part of the bid metadata.

3. **Backend capabilities** — Provider publishes what its backend supports (streaming, tools, vision). Could be an extension to model registration.

4. **Health/load endpoint** — Provider exposes current load (in-flight requests, queue depth, estimated latency). Consumers use this for intelligent routing when multiple providers exist.

5. **Standardized error responses** — When the backend rejects a request (rate limit, context too long, unsupported feature), the proxy-router should return a structured, parseable error — not an unencrypted blob with `Signature: "0x0"`.

## Impact on Pistachio

Until the protocol addresses these gaps, Pistachio must:
- Discover limits empirically (send requests, observe failures)
- Track per-provider observed capacity at runtime
- Return 429 immediately when a provider is at observed capacity
- Never retry to the same provider on a capacity timeout (it's at capacity, not broken)
- Surface these limits in the UI so users understand what they're getting
- Accept that the number of staked sessions ≠ the number of usable concurrent slots
