# Gotchas & Battle Scars

Hard-won operational lessons. Most of these are properties of the **Morpheus
network and providers**, not bugs in Pistachio — but you must account for them.

## Auto-staker fee drain (account for it)

The naive assumption "MOR returns in full because `pricePerSecond=0`" is wrong:
the contract takes a small fee on close. Observed: a 50.0000 MOR stake returned
~49.8423 MOR (~0.3%). An auto-staker that cycles stake → expire → close →
restake indefinitely accumulates these fees and will trend the wallet toward
zero over thousands of cycles (observed ~157 MOR over ~1000 sessions).

Mitigations:
- Treat each open/close cycle as costing ~0.3% of stake, on top of ETH gas.
- **Stake larger, cycle less** — fewer cycles, fewer fees and less gas.
- Add a minimum-balance guard so the auto-staker can never fully drain.
- Stop the plan manager (`POST /admin/api/plan/stop`) when not serving traffic.

## Close requires a provider-signed report — or MOR locks for ~24h

`closeSession` succeeds immediately (`closeoutType=0`, MOR returned same block)
**only** when accompanied by a provider-signed `session.report` receipt. Without
it, the close becomes a dispute (`closeoutType=1`) and the stake enters a ~24h
on-hold bucket, recoverable later via `withdrawUserStakes`.

The current Diamond rejects a user-signed close with
`InsufficientRightsForOperation(address,address)` (selector `0x2e980d14`). So the
close path must always: request `session.report` over TCP, then call
`closeSession` with the provider's receipt. If the provider is uncooperative, the
session is classified `locked` (not `reclaimable`) — showing locked MOR as
reclaimable would be dishonest accounting.

> The "store the provider endpoint at stake time" decision exists precisely for
> this: at close time the provider's on-chain address may differ from its
> marketplace address (delegation), so close must use the stored endpoint
> directly. See [../architecture/session-lifecycle.md](../architecture/session-lifecycle.md).

## Providers dispute idle sessions

A session opened but never used can be force-closed by the provider as a dispute,
sending the stake through the 24h hold. MOR is not lost (auto-withdraw recovers
it), but the cycle (open → dispute → hold → withdraw → restake → dispute) looks
alarming and bleeds the per-close fee each time. Don't open sessions you won't
use.

## Provider concurrency ≠ session count

Staking N sessions means you paid for N lanes on-chain. It does **not** mean the
provider's backend can serve N concurrent prompts. The provider's `ConcurrentSlots`
gate is checked only at `session.request` (open), never at `session.prompt`. The
real ceiling is the backend LLM (Venice/vLLM/Ollama/...) and its rate limit,
which is invisible to consumers.

Observed: the main public provider served ~2 concurrent prompts before excess
requests hung until timeout. Practical safe range is ~4-6 concurrent models with
1 lane each. Excess prompts hang for the full read timeout and then retry into the
same wall.

## TCP read timeout is 120s, and it covers the whole response

Pistachio reads each provider response as one blob with a **120-second** TCP read
timeout (connect timeout 10s). Because there is no per-token streaming yet, a long
response that takes longer than 120s to fully generate times out — even though the
provider is actively producing tokens. This is why success rates degrade at high
output-token counts. See the streaming note in
[../roadmap/README.md](../roadmap/README.md).

## Output-token ceilings are provider-specific

The main public provider becomes unresponsive above ~920 output tokens (timeout,
not truncation). This is the provider's backend configuration, not the protocol or
the client: a correctly-configured backend served identical requests up to 8,000
output tokens with zero failures. Consumers cannot discover a provider's ceiling
before staking — you find it by failing.

## Large prompts fail with "invalid signature" (~1K-token effective context)

The Go proxy-router re-serializes incoming JSON before verifying the signature
hash. Go's `json.Marshal` and Rust's `serde_json` produce different bytes for the
same data (unicode escaping, field order), so larger payloads diverge and the
provider rejects them as "invalid signature." Short ASCII prompts survive; prompts
above roughly 3.5KB (~800-1000 tokens) almost always fail.

This is a **provider-side bug with no client-side fix** that preserves full
context. Pistachio detects the error after a large payload and reclassifies it as
`payload_too_large`, then fails over — but if all providers run the same
proxy-router, all attempts fail identically.

## max_tokens handling

The HTTP edge defaults `max_tokens` to 32768. Many provider LLM backends reject
that. Pistachio strips the 32768 default before sending to the provider (sends no
`max_tokens`, letting the backend use its own limit). Explicit user values are
forwarded unchanged. Net effect: callers should set a sane explicit `max_tokens`
rather than relying on backend defaults, which vary wildly across providers.

## Provider error strings are unstructured

A provider error may originate from the provider, its backend, or the model, and
arrives as one opaque string (sometimes a raw LiteLLM Python traceback,
sometimes an HTTP 429 from the backend's own quota). There is no structured error
envelope and no protocol version field. Build retry/attribution logic
defensively; don't assume an error means the provider is down.

## ECIES: the HMAC must include the IV

Provider responses may be ECIES-encrypted (go-ethereum compatible: secp256k1
ECDH + AES-128-CTR + HMAC-SHA256). The HMAC tag covers `IV || ciphertext`, not
just the ciphertext. Getting this wrong silently fails all encrypted inference —
it cost the project 90 days of silent failures historically. If you touch the
crypto, this is the trap.

## Operational

- **Single instance only.** In-memory operation registry / session pool / lane
  manager. Multiple instances per wallet split-brain. (`fly scale count 1`; no
  `replicas > 1`.)
- **~30s sync cooldown after stake.** A new session is excluded from inference
  for ~30s while the provider indexes it from chain. "No active session" right
  after staking is usually this, not an error.
- **Free RPC rate limits (429).** The failover pool auto-rotates; set
  `MORPHEUS_RPC_URL` to a private endpoint for reliability.
- **Circuit breaker** trips after sustained consecutive provider failures and
  blacks out the endpoint with exponential backoff (capped at 300s); any success
  resets it. State is in-memory and lost on restart.
