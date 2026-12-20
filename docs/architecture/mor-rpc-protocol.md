# MOR-RPC TCP Protocol

The wire protocol between Pistachio (consumer) and Morpheus providers. There is no
formal published spec; this is reverse-engineered from the Go proxy-router source
and live network testing, and verified against Pistachio's implementation
(`src/morrpc/`).

## Transport

| Property | Value |
|---|---|
| Layer | Raw TCP (not HTTP, not WebSocket) |
| Default port | 3333 |
| TLS | None |
| Framing | JSON object + `\n`, then TCP write-shutdown |
| Read completion | Read until valid JSON or timeout |
| Connection reuse | None - each method call opens a NEW TCP connection |

Every interaction is a separate connection:
`Connect → write JSON\n → shutdown(write) → read response → close`.

## Pistachio timeouts

| Operation | Timeout | Source |
|---|---|---|
| TCP connect | 10s | `src/morrpc/tcp/framing.rs` |
| Read, buffered path (`session.request` / `session.report`, and the fallback) | **120s** | `src/morrpc/tcp/send.rs` |
| Read, streaming path (`session.prompt`) | 90s to first chunk, 120s inactivity, 900s ceiling | `src/morrpc/tcp/stream.rs` |

Since v0.32.0 (merged 2026-09-07) `session.prompt` reads stream: the deadline
resets on every chunk, so a long generation no longer times out while the provider
is producing tokens. The 120s whole-response timeout still applies to the buffered
path, which is the fallback when streaming fails and the transport for the short
control calls.

## Core methods

### `session.request` - provider approval

Consumer requests permission to stake. Signed params (field order is critical):
`user` (lowercase 0x hex), `key` (uncompressed secp256k1 pubkey, `04`-prefixed),
`spend` (wei), `timestamp` (**milliseconds**), `bidid` (bytes32 hex). Response:
`approval` (ABI-encoded), `approvalSig` (provider ECDSA), `providerPubKey`
(ephemeral pubkey for ECIES). The approval has a short TTL - staking late fails
on-chain with `SessionApprovalExpired()` (`0x69edda4d`).

A provider-side capacity gate (`ConcurrentSlots`) may reject this with "Provider
at capacity" / "no capacity". This is checked at `session.request` only - never at
`session.prompt` (see [../security/gotchas.md](../security/gotchas.md)).

### `session.prompt` - inference

Sent after `openSession` + cooldown. Signed params: `sessionid` (bytes32),
`message` (JSON-stringified OpenAI chat body), `timestamp` (ms). Response is the
backend's chat-completion JSON, either plaintext or ECIES-encrypted (see below).
`session.request` is sent once per session (the provider pubkey is cached); only
`session.prompt` repeats per request.

### `session.report` - close receipt

Returns a provider-signed receipt required for a clean close. The receipt is
ABI-encoded: `(bytes32 sessionId, uint256 chainId, uint128 timestamp, uint32
tpsScaled1000, uint32 ttftMs, uint32 inputTokens, uint32 outputTokens)`. The
TPS/TTFT/token metrics are signed and submitted on-chain at close, but there is no
consumer API to read them back.

## Signing

For every method: serialize the unsigned params to JSON (in the field order above)
→ `hash = keccak256(json)` → `signature = ecdsaSign(hash, walletPrivKey)` (65-byte
recoverable) → prepend a `signature` field to the final JSON.

> **Trap:** large prompts have been observed getting rejected as "invalid
> signature" above ~1K-token effective context, but only with the
> provider.mor.org provider; other providers handled large prompts fine. It is
> provider-specific, not a universal protocol bug, and the root cause is not
> confirmed. See [../security/gotchas.md](../security/gotchas.md).

## ECIES (go-ethereum compatible)

Provider responses may be encrypted. Wire format:
`ephemeral_pubkey(65) || IV(16) || ciphertext(N) || HMAC(32)`.

- Curve: secp256k1 (ECDH with the consumer pubkey from `session.request`)
- KDF: concatKDF (SHA-256, single pass)
- Cipher: AES-128-CTR
- HMAC: HMAC-SHA-256 over **`IV || ciphertext`** (the IV is included)

The IV-in-HMAC detail is the classic trap - omitting it silently fails all
encrypted inference. Implementation: `src/morrpc/crypto.rs`. The encrypted blob
may arrive in `result.message` or `error.message`; Pistachio handles both and
retries once with a fresh `session.request` key exchange if decryption fails.

## Errors

Provider errors arrive as unstructured strings (sometimes raw backend tracebacks).
Common provider strings: "Provider at capacity", "Session is closed", "session
expired", "session cannot be loaded", "Failed to authenticate signature". There is
no structured error envelope and no protocol version field.

On-chain (Diamond) revert selectors worth knowing:

| Selector | Meaning |
|---|---|
| `0x69edda4d` | `SessionApprovalExpired()` - approval TTL exceeded |
| `0x2e980d14` | `InsufficientRightsForOperation()` - user-signed close rejected |
| `0xe9fb372e` | `SessionAlreadyClosed()` |
| `0x1de03f33` | `SessionBidNotFound()` - bid retracted |

When a bid is retracted or a provider returns a model error, Pistachio quarantines
the bid id for 30 minutes (`src/client/resolve.rs`) and refreshes the marketplace
snapshot, and does a pre-flight bid-active check before spending gas.

## Other methods (exist, not used by Pistachio)

The proxy-router implements nine TCP methods total. Beyond the three session
methods, there are `network.ping` (health probe; returns provider build version),
`agent.get_tools` / `agent.call_tool` (agent tooling), and
`session.prompt.stream.start|chunk|end` (chunked audio upload). Pistachio does not
use these.
