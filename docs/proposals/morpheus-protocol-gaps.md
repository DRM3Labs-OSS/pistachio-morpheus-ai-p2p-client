# Morpheus Compute Protocol: Observations from an Independent Implementation

**Context:** MRC05 (Yellowstone Compute Model) defines the compute architecture. MRC25 (Lake Travis) extends it for decentralized inference. MRC57 addresses deployment best practices. This document complements those MRCs with findings from building an independent consumer node against the live network.

## Summary

We built [Pistachio](https://drm3.network), a Rust consumer node for Morpheus decentralized AI inference. It talks directly to the Diamond contract on Base and communicates with providers over the MOR RPC protocol. It works. Users stake MOR, open sessions, run inference, close sessions, get MOR back.

Building it took months of reverse-engineering the Go reference implementation. Along the way we discovered protocol details that aren't documented anywhere, contract behaviors that contradict published specs, and tooling gaps that will hit every future builder the same way they hit us.

This document shares those findings and proposes five areas where the Morpheus project could reduce friction for the growing builder ecosystem.

## Architecture

```
                         +-------------------+
                         |  Diamond Contract  |
                         |   (Compute, Base)  |
                         +--------+----------+
                        RPC /            \ RPC
                           /              \
              +-----------+--+        +---+-----------+
              |  Consumer    |  TCP   |   Provider    |
              |  Node        +--------+   Node        |
              |  (Pistachio) | MOR RPC|  (proxy-router)|
              +--------------+--------+---------------+
```

Both sides interact with the same Diamond contract via RPC. Consumer and provider communicate directly over TCP using the MOR RPC protocol. There is no intermediary.

## Proposal 1: Contract Deployment Transparency

*Related: MRC57 (Best Practice Stages for Deployment of New MRI Versions)*

**Problem.** The Diamond contract is upgradeable (EIP-2535). Facets are swapped without git tags, release notes, or advance notice. Builders cannot determine which source code matches the deployed bytecode.

**What we do today.** We vendor the Morpheus smart contract source, pin it to a GitHub tag, and run an ABI verification script against live on-chain selectors every two weeks. DiamondCut events can be monitored to detect facet upgrades within seconds. We maintain a manual `deployed.json` tracking 5 facets, their addresses, deploy dates, and ABI match status.

**What we've hit.** SessionRouter behavior changed (provider-signed close became required, error `0x2e980d14`) without any documentation update. We discovered this when session closes started reverting on-chain.

**Ask.**
- Tag mainnet deployments in the Morpheus GitHub repo with the commit hash deployed
- Publish a contract upgrade schedule (even if approximate) so builders can plan
- Emit a structured event or maintain a registry of current facet addresses and their source commits

## Proposal 2: MOR RPC Protocol Specification

*Related: MRC05 (Yellowstone Compute Model) defines the session/bid architecture but not the TCP wire protocol*

**Problem.** The TCP protocol between consumer and provider nodes has no formal specification. The only documentation is the Go source code of proxy-router.

**What we reverse-engineered.**
- **Framing:** JSON message + newline character + TCP write-shutdown. Earlier community discussions disagreed on whether the connection stays open. It does not.
- **Timestamps:** Milliseconds, not seconds. Getting this wrong produces valid-looking requests that providers silently reject.
- **Signature field ordering:** Must match Go struct serialization order (`user, key, spend, timestamp, bidid`). No spec defines this.
- **ECIES encryption:** Provider responses may be encrypted using go-ethereum's ECIES implementation. The HMAC tag must include the IV (`messageTag(Km, IV || ciphertext, s2)`). We got this wrong for 90 days because the Go source is ambiguous without the specific `concatKDF` context. All encrypted inference failed silently during that period.
- **session.report:** Provider-signed close receipt is required for immediate MOR return. User-signed close triggers a dispute (closeoutType=1) with a 24-hour MOR hold. This is not documented in the session economics spec.
- **Streaming:** ECIES key exchange fails for streaming responses. Chunked decryption produces errors. We work around this by requesting non-streaming responses only.

**Impact.**
- 90-day ECIES bug affected all encrypted models
- 180 MOR syphoned from one wallet due to undocumented `isDirectPaymentFromUser` flag behavior
- 157 MOR in undocumented per-close fees across 996 sessions

**Ask.**
- Publish a protocol specification covering methods (`session.request`, `session.prompt`, `session.report`), framing, field ordering, signature schemes, and ECIES parameters
- Include test vectors for the ECIES implementation (key derivation, encryption, HMAC) so implementers in any language can validate their crypto against known-good inputs
- Version the protocol so breaking changes can be detected and handled

## Proposal 3: Shared Protocol Library or Reference Test Suite

**Problem.** Every new consumer or provider implementation must reimplement the full MOR RPC protocol from scratch. We built it in Rust. A Python builder would start from zero. A JavaScript builder would start from zero. Each will discover the same undocumented behaviors through the same trial-and-error process.

**What exists today.** The Go proxy-router is the only implementation. It serves as both the specification and the only test fixture. Building against it means holding the provider side still while developing the consumer side. There is no way to validate a consumer implementation without a live provider.

**Ask.** One or both of:
- **Reference test suite:** A set of test cases (request/response pairs, signed messages, encrypted payloads) that any implementation can run offline to validate protocol compliance. Language-agnostic, JSON-based.
- **Shared library:** Extract the TCP communication and ECIES crypto into a standalone library with a C ABI or WASM target. Any consumer or provider in any language could link against it for the protocol layer and focus their effort on the application logic.

## Proposal 4: Provider Response Contract

**Problem.** There is no defined contract for what a provider returns on success or failure. Providers proxy to arbitrary backends (LiteLLM, Venice, vLLM, Ollama) and forward whatever that backend returns, including raw error messages, rate limits, and stack traces that have nothing to do with the consumer or the Morpheus network.

**What we see in practice.**
- A Venice backend returns HTTP 429 "rate limit exceeded" for the provider's own API quota. The consumer receives this as a Morpheus inference error, with no way to distinguish "network problem" from "provider's backend is overloaded" from "your request is malformed."
- Provider returns "invalid signature" when the actual issue is payload size exceeding an undocumented limit.
- Thinking models (Kimi K2.5) consume all `max_tokens` on internal reasoning, return empty visible content. The provider reports success with an empty response body. The consumer cannot tell the difference between "model chose to say nothing" and "something broke."
- Provider returns raw LiteLLM Python tracebacks as the error message.

**Impact.** In one test sweep: 12 requests, 4 errors (33% failure rate). Two were "provider rejected request" (ambiguous), two were "provider returned empty response" (ambiguous). We cannot build reliable retry logic, error attribution, or provider quality scoring without structured error codes.

**What the protocol needs.**
- A defined response envelope: `{ "status": "ok" | "error", "data": ..., "error_code": "...", "error_source": "provider" | "backend" | "model" }`
- A finite set of provider error codes: `capacity_exceeded`, `model_not_found`, `invalid_request`, `backend_error`, `rate_limited`, `timeout`
- Clear separation between provider-level errors (session invalid, capacity full) and backend-level errors (model crashed, rate limited, empty output)

**Ask.** Define a response schema for the MOR RPC protocol. Providers should classify errors before forwarding them. Consumers should never receive raw backend stack traces through a protocol-level channel.

## Proposal 5: Provider Quality and Accountability

**Problem.** There is no mechanism for reporting provider issues, no on-chain quality metrics, and no way for consumers to make informed staking decisions. A provider can be intermittently broken, return errors 30% of the time, or silently drop requests, and the only recourse is to close the session and lose the staking window.

**What exists today.** tech.mor.org shows provider uptime, but it is a simple ping. A provider can respond to pings while returning garbage on actual inference requests. There is no success rate, no latency tracking, no error rate, and no dispute history visible to consumers before they stake.

**What we built ourselves.** During development we swept every model on the network (20+ models, all providers) and tracked per-provider, per-model success rates, latency, and failure patterns to build a model health picture and provider quality scoring. None of this data exists at the protocol level. Every consumer has to build their own quality infrastructure from scratch.

**What we've hit.**
- Providers that pass pings but fail 25%+ of inference requests
- Providers that register models they can't actually serve (model_not_found from their backend)
- Providers that dispute idle sessions (closeoutType=1), locking consumer MOR for 24 hours with no explanation
- No way to report a bad provider experience. No feedback channel. No reputation consequence.

**Where do consumers go when something breaks?** Discord is a general community channel owned by Morpheus. It is not a support system. It has no ticketing, no per-provider routing, no SLA tracking. A consumer experiencing inference failures from a specific provider has no way to contact that provider, report the issue, or get resolution. The provider is an anonymous address on-chain with a TCP endpoint. There is no website, no support channel, no documentation link, no contact information of any kind.

**Ask.**
- On-chain or off-chain provider quality metrics: success rate, average latency, dispute rate, computed from actual session data (not pings)
- Provider quality visible in the Marketplace contract or a companion registry, so consumers can compare before staking
- Consider slashing or reputation penalties for providers with sustained high error rates or frequent disputes
- **Provider registration requirements:** Providers should write to the chain (or a companion registry) their website (optional), support channel (mandatory: email, Telegram, Discord server, or other contact method), and documentation link. This is the minimum bar for operating a paid service.
- **Governance verification:** Morpheus governance should verify that registered providers meet minimum standards: a reachable support channel, basic documentation of supported models, and stated capacity. Providers that fail to meet these standards should not appear in the Marketplace or should be flagged for consumers.
- **Provider profile page:** The Marketplace contract or a standard registry should support a provider profile that consumers can inspect before staking: models offered, uptime history, support contact, dispute rate. Right now, consumers stake blind.

## Proposal 6: Provider Output Capability Advertisement

*New — based on throughput audit findings May 29–30, 2026*

**Problem.** Consumers cannot determine a provider's maximum output token capacity before staking MOR and sending requests. The on-chain marketplace advertises models and prices but not output limits, concurrent capacity, or backend configuration. Consumers discover limits only through failure.

**What we found.** DRM3 conducted a controlled throughput audit over May 29–30, 2026 (354 requests across 3 test phases, 2 providers, 8 models, 7 token tiers from 250–8,000). Key findings:

| Max Output Tokens | Existing Provider (0xb399e) | DRM3 Provider (0x0786...) |
|---|---|---|
| 250 | 100% (73/73) | 100% (48/48) |
| 500 | 97% (48/49) | 100% (34/34) |
| 750 | 90% (18/20) | 100% (23/23) |
| 1,000 | 0–80% (model-dependent) | 100% (19/19) |
| 1,500 | 6–83% (model-dependent) | 100% (16/16) |
| 4,000 | Not tested | 100% (14/14) |
| 8,000 | Not tested | 100% (25/25) |

The existing provider becomes unresponsive above ~920 output tokens. DRM3 stood up its own Morpheus provider node (Lumerin Node v7.1.0) backed by Venice AI and ran the identical benchmark through the identical Morpheus TCP protocol: 179 requests, 179 successes, 0 failures. Same client (Pistachio), same protocol (MOR RPC), same model names — different provider backend configuration.

The ~920 token ceiling is the existing provider's backend configuration, not the protocol. But consumers have no way to know this before staking.

**What the protocol needs.**
- Providers should advertise their maximum output token capacity per model — either on-chain (in the bid) or via a protocol-level capability query
- The `network.ping` response already returns provider software version; it should also return per-model output limits and concurrent capacity
- The marketplace should surface provider output capability so consumers can make informed staking decisions

**Ask.** Add output capability fields to the provider bid schema or to a companion capability registry. At minimum: `max_output_tokens` per model. Ideally also `concurrent_slots` and `backend_type`.

## Proposal 7: Default `max_tokens` in the Protocol Stack

*New — based on ecosystem-wide audit May 30, 2026*

**Problem.** No Morpheus client in the entire ecosystem sends a default `max_tokens` value. When the consumer omits `max_tokens`, the value depends entirely on the provider's LLM backend defaults — which vary wildly and are often unexpectedly low.

**What we found.** We audited every Morpheus client:

| Client | max_tokens sent | Source |
|---|---|---|
| Lumerin Desktop UI | None | `Chat.tsx` sends `{stream: true, messages: [...]}` only |
| Morpheus API Gateway | None (passthrough) | `ChatCompletionRequest.max_tokens` defaults to `None`, excluded from request |
| morpheus-chatbot | None | `streamText()` call has no maxTokens parameter |
| MoRAgents | None (main chat path) | Only internal tool calls set values (500, 1500, 20) |
| EverClaw/MorpheusSkill | None (P2P path) | Proxy passes body unchanged; bootstrap sets 8192 for gateway path |
| Claude adapter in pnode | 1024 (hardcoded) | `claudeai.go:103` — the only place in the stack that sets a value |

**Impact by backend.** When no `max_tokens` is sent, the LLM backend uses its own default:
- Ollama: 128 tokens (`num_predict` default)
- vLLM: 16 tokens (non-chat default)
- llama.cpp: varies by config
- Venice API: model-dependent, typically 2,000–4,000

This means the same prompt to the same model through the same protocol produces wildly different output lengths depending on which backend the provider happens to run. A user asking a complex question may get 128 tokens from one provider and 4,000 from another — or a timeout from a third.

**What the protocol needs.**
- The proxy-router should inject a sane default `max_tokens` (e.g. 4096) when the consumer omits it, so behavior is predictable across providers
- Alternatively, the protocol specification should document the expected behavior when `max_tokens` is omitted: "providers MUST generate up to their model's maximum context length" or "providers SHOULD default to N tokens"
- Consumer clients should be encouraged to always send `max_tokens` explicitly

**Ask.** Define a protocol-level default for `max_tokens` when the consumer omits it. The current behavior — "whatever the backend happens to do" — is not a specification, it's an accident.

## Appendix: DRM3 Provider as Evidence

DRM3 operates a Morpheus provider node (`0x07863577F487F04339c92711C2124390E9df6345`) as an independent verification of the Morpheus protocol. This provider:

- Runs Morpheus Lumerin Node v7.1.0 (Docker, from GHCR)
- Backend: Venice AI API (direct HTTP)
- Registered 5 models on-chain with corresponding bids
- Staked provider deposit and model registration via 12 on-chain transactions
- Serves inference through the standard Morpheus TCP protocol

**Purpose:** To isolate whether observed limitations (token ceiling, timeouts, instability) are in the protocol, the client, or the provider's backend. The DRM3 provider eliminates the protocol and client as variables — same Pistachio client, same MOR RPC protocol, different backend. Result: 179/179 at 100% across all token levels.

This provider is available for reference and can be pointed to in the MRC as independent evidence that the protocol handles high token counts correctly when the backend is properly configured.

## Closing

Pistachio proves the Morpheus compute protocol is language-agnostic. A Rust consumer talks to Go providers through a Diamond contract on Base, and it works. DRM3's own provider node proves the protocol handles output up to 8,000 tokens with zero failures when the backend is properly configured. That is a strong foundation.

The path from "Go reference implementation" to "multi-language ecosystem" requires the protocol to be documented independently of any one implementation, provider output capabilities to be discoverable before staking, and sensible defaults where the current stack has none. Right now, consumers discover limitations through failure. That works for early builders. It does not work for the production ecosystem Morpheus is building.

## About

This document was written by the [DRM3](https://drm3.network) team, builders of Pistachio (Rust consumer node for Morpheus), a Morpheus provider node, and related Morpheus infrastructure. We are active builders who want the ecosystem to grow. These proposals come from direct implementation experience including a controlled throughput audit across multiple providers, not theory.

## References

- [MRC05: Yellowstone Compute Model](https://github.com/MorpheusAIs/MRC/blob/main/IMPLEMENTED/MRC05.md)
- [MRC25: Lake Travis - Decentralized AI Inference](https://github.com/MorpheusAIs/MRC/blob/main/IN%20PROGRESS/MRC25.md)
- [MRC57: Best Practice Stages for Deployment](https://github.com/MorpheusAIs/MRC/blob/main/IN%20PROGRESS/MRC57.md)
- [MRC Repository](https://github.com/MorpheusAIs/MRC)
- [Provider stress test report](../reports/2026-05-22-morpheus-provider-stress-test.md)
- [Morpheus API Gateway Source](https://github.com/MorpheusAIs/Morpheus-Marketplace-API)
- [Morpheus Lumerin Node Source](https://github.com/MorpheusAIs/Morpheus-Lumerin-Node)
