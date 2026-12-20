# Known Issues, Protocol Gotchas & Lessons Learned

Hard-won engineering lessons, Morpheus protocol quirks, and known limitations — distilled into one clean reference for both human operators and AI coding agents. Genuine security threat boundaries and key-handling posture live in [threat-model.md](threat-model.md).

---

## 1. Base Diamond Session Lifecycle & the ~24h MOR Hold

Two separate contract behaviors apply when closing any session on Base mainnet's Morpheus Diamond (`0x6aBE1d282f72B474E54527D93b979A4f64d3030a`):

1. **Always close with a provider-signed `session.report` receipt (non-dispute).**
   Without it, the close becomes a dispute (`closeoutType=1`), or the Diamond rejects a user-signed close with `InsufficientRightsForOperation(address,address)` (selector `0x2e980d14`). Never pull back active sessions early — let them expire naturally so Auto-Reclaim (ON by default) fetches the provider-signed report cleanly.
2. **Closed collateral enters the ~24h `getUserStakesOnHold` (`LOCKED`) bucket — even after natural expiry and a valid provider-signed non-dispute close.**
   Verified live on Base mainnet (December 2026): returned MOR moves into `hold_` for ~24 hours before becoming `available_` for `withdrawUserStakes`. Pistachio's background Auto-Reclaim automatically sweeps unlocked `available_` MOR back to your liquid wallet whenever it unlocks — even when Auto-Staker is paused.
   - **Rule of thumb:** Don't churn rapid 5–10m test sessions on a tight wallet. Size production lanes for multi-hour utility (`1.5h–24h`) or maintain a ~2× rolling MOR float so yesterday's unlocked stakes sweep back as today's lanes expire.
3. **Store the provider endpoint at stake time.**
   A provider's runtime signing key can differ from its marketplace registration address (delegation). Storing the endpoint at stake time guarantees close/reclaim can always reach the exact provider for `session.report`.
4. **Providers can dispute idle sessions.**
   Opening a session and never sending prompts can cause a provider to force-close it as a dispute, burning ETH gas and routing your MOR through the 24h hold. Don't stake lanes you don't plan to use.

---

## 2. Provider Quirks & Concurrency Ceilings

- **1 session = 1 lane, but provider backend slots are finite.**
  Staking 20 sessions on a single host does not mean that host's backend LLM can serve 20 simultaneous requests. Live Base mainnet testing showed top hosts enforce ~8 concurrent backend slots before returning `502 RPC error: no capacity`. Pistachio's `PISTACHIO_MAX_LANES_PER_PROVIDER` (default `8`) automatically spills larger swarms across multiple live providers.
- **~30s sync cooldown after opening a session.**
  Newly staked sessions are held out of inference routing for ~30s while the provider indexes the on-chain `SessionOpened` event. A brief "no active session" immediately after staking is normal.
- **Output-token and context ceilings vary by provider.**
  Some providers silently hang above ~920 output tokens or reject large prompts with an `"invalid signature"` error; other providers stream `105K–143K` prompt tokens and `5,000+` output tokens cleanly. Pistachio strips the HTTP edge's `32768` default `max_tokens` (so backends don't choke on an unrequested huge default) while forwarding explicit caller `max_tokens` unchanged.
- **Provider error strings are unstructured.**
  Upstream errors can arrive as raw Python tracebacks or opaque `429` strings with no schema version. Pistachio classifies transport/capacity errors defensively and fails over to healthy lanes.
- **Observed stake drift on close.**
  On rare occasions, provider/pricing modes can return slightly less MOR than originally staked (~0.3% observed once). Always keep a modest MOR/ETH buffer for unattended Auto-Staker loops and stop the plan loop when idle.

---

## 3. Cryptography & Wire Protocol Traps (For Contributors & Agents)

- **ECIES HMAC must include the IV.**
  Morpheus provider responses use go-ethereum ECIES (`secp256k1` ECDH + AES-128-CTR + HMAC-SHA256). The HMAC covers `IV || ciphertext`, **not** just ciphertext. Getting this wrong silently breaks every encrypted inference response — historically one of the hardest-to-spot bugs in the stack.
- **Base Diamond `session.report` uses `EIP-191(keccak256(abi_bytes))` and Unix milliseconds.**
  When building or testing a provider node (`src/provider_node/`), provider signatures over the 224-byte report payload must apply the Ethereum signed-message prefix (`\x19Ethereum Signed Message:\n32`) and use millisecond timestamps (`v = 27/28`).
- **Streaming TCP reads vs. buffered fallback.**
  Inference streams token-live over TCP under rolling deadlines (90s to first chunk, 120s mid-stream inactivity, 900s ceiling). The legacy 120s whole-response read timeout only triggers if you disable streaming (`PISTACHIO_STREAM_READS=0`) or fall back to buffered mode.

---

## 4. Free Base RPC & Operations Notes

- **Why free RPCs used to 429 — and how v1.0.0 fixes it.**
  Free Base RPCs rate-limit bursty `eth_getLogs` and single-endpoint polling. Pistachio combines [`drm3-rpc-pool`](https://github.com/DRM3Labs-OSS/drm3-rpc-pool) (10 verified free peers, capability-routed `eth_getLogs`, per-peer `max_rps = 4`, `max_in_flight = 2`) with Multicall3 read batching (~98% fewer calls), cancel-safe singleflight caching (RAII `InflightGuard` so cancelled callers never deadlock waiters), and pooled Alloy writes that preserve EVM reverts without blacklisting healthy peers.
- **Single instance per wallet.**
  The session pool, lane manager, and operation registry are in-memory. Running two Pistachio instances against the same wallet will race nonces and split-brain lane tracking (`fly scale count 1`; never `replicas > 1`).
- **Circuit breaker state is in-memory.**
  Sustained consecutive provider failures trip an exponential backoff breaker (capped at 300s) that clears on any successful request or process restart.

---

## 5. Known Limitations

- **Gateway API keys are stored unhashed in local SQLite (`~/.pistachio/keys.db`).**
  Protect filesystem permissions (`0600`) on `~/.pistachio/` in shared environments; hashed one-time-reveal key storage is a straightforward future improvement.
- **Two parallel chain-derived session views exist internally.**
  The live `SessionPool` (routing) and `ChainSessionCache` (accounting UI) stay reconciled via background refresh; unifying them into one store is an architectural cleanup item.
- **No on-chain image/video inference bids at the time of this writing (December 2026).**
  Base mainnet marketplace bids are currently LLM text/reasoning/coding models; Pistachio focuses on OpenAI (`/inference/v1/chat/completions`) and Anthropic (`/inference/v1/messages`) streaming.
