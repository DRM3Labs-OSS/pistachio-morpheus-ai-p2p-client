export const MARKDOWN = `# Morpheus Providers — Limits & Operational Reality

What you're actually getting when you stake MOR on the Morpheus network.

## Provider Architecture

A Morpheus "provider" is three independent layers. Only the first is visible to you before you stake.

**Layer 1: On-Chain (visible)** — A wallet address with registered bids. Each bid declares a model name and a price per second. This is all you can see before staking. The bid does not declare capacity, max tokens, context limits, or throughput.

**Layer 2: Proxy-Router (opaque)** — A Go binary (morpheus-lumerin-node) listening on a TCP port. Handles session.request, session.prompt, and session.report. Has internal settings like ConcurrentSlots per bid that limit how many sessions it will approve. These settings are not visible on-chain.

**Layer 3: LLM Backend (opaque)** — The actual inference engine — vLLM, LiteLLM, a Venice API key, or anything else. The backend has its own max_tokens, context window, GPU count, and concurrency limits. None of these are exposed through the Morpheus protocol.

## Sessions, Lanes, and Concurrency

- **Session** = on-chain MOR lock. Created by openSession(). Your MOR returns when you close. A session is a billing relationship with the provider.
- **Lane** = Pistachio's local mutex. One request per session at a time. The Morpheus protocol enforces 1 concurrent request per session at the provider.
- **20 sessions to the same provider ≠ 20x throughput.** If the provider has 1 GPU, requests queue at the backend. More sessions to one provider increases your queue depth, not your throughput.
- For real concurrency, you need sessions across **different providers** serving the same model.

## Token Limits: Catalog vs Reality

- The model catalog says "128K context, 8192 max output." Those numbers describe the **model architecture** — what the model was trained to support. They do NOT describe what the provider is configured to serve.
- There is no field in the Morpheus bid structure for providers to declare their actual configured max_tokens, context limit, or throughput. Consumers discover these limits by hitting them.
- **Observed:** provider.mor.org returns ~1,800 completion tokens regardless of max_tokens in the request. The response comes back with finish_reason: stop as if the model chose to stop, but the backend is silently capping output.

## Behavior Under Load

Based on sustained testing against provider.mor.org (2026-05-19):

| Load | RPM | Median Latency | Success | Notes |
|------|-----|---------------|---------|-------|
| Light (1-2 concurrent) | ~300 | 1.5s | 98% | Short prompts |
| Medium (5 concurrent, 8K requested) | 6 | 23s | 80% | Completions capped ~1,800 tokens |
| Heavy (10 concurrent) | ~300 | varies | ~96% | Provider timeouts at 90s |

## Known Providers

### provider.mor.org:3333
- IP: 3.149.92.95 (AWS) | Address: 0xb399...e362
- 30+ models: Qwen, Kimi, GLM, DeepSeek, Hermes, Llama
- **Limit:** ~1,800 completion tokens regardless of request
- **Limit:** Concurrent inference limited to 2-3 simultaneous requests
- All models behind one endpoint

### 5.161.177.217:3333
- Address: 0x08c6...7778 | Models: DeepSeek-V3.2, GLM-5, GLM-5.1, Kimi-K2.5
- Independent from provider.mor.org. Not yet tested.

### morpheus.lmn.lumerin.io:3333
- Lumerin team. Single model: hermes-4-14b. Not yet tested.

## Protocol Gaps

Things the Morpheus protocol does not currently expose that consumers need:

1. **No capacity advertisement.** Providers don't declare ConcurrentSlots on-chain.
2. **No token limit declaration.** Bids don't include the provider's actual configured max_tokens.
3. **No throughput metrics.** No way to compare providers before staking.
4. **No model name standard.** Providers choose bid strings freely. Different providers can hash different strings for the same model.

---
*Last updated: 2026-05-19. Based on live Morpheus network testing by Pistachio.*
`;
