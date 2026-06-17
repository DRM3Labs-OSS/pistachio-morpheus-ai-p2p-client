# MOR-RPC v1.0 — TCP Wire Protocol Reference

Every field, every error code, every connection. From proxy-router source and live network testing.

---

## Transport

| Property | Value |
|----------|-------|
| Layer | Raw TCP (not HTTP, not WebSocket) |
| Default port | 3333 |
| TLS | None |
| Framing | JSON object + `\n` + TCP write-shutdown |
| Read completion | Read until valid JSON or timeout |
| Connection reuse | None — each method call opens a NEW TCP connection |
| Keepalive | TCP keepalive 10s (optional, client-side) |

## Connection Lifecycle

Every protocol interaction is a **separate TCP connection**:

```
Connect → Write JSON\n → Shutdown(Write) → Read response → Close
```

There is no persistent connection, no multiplexing, no pipelining.

---

## Methods (Core)

### `session.request` — Provider Approval

Opens TCP connection #1. Consumer requests permission to stake a session.

#### Request

```json
{
  "id": "<uuid>",
  "method": "session.request",
  "params": "<signed-params-json>"
}
```

#### Signed Params (field order is critical)

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `user` | string | Consumer wallet address, **lowercase** hex with `0x` prefix |
| 2 | `key` | string | Consumer uncompressed secp256k1 public key (130 hex chars, `04` prefix) |
| 3 | `spend` | string | Stake amount in **wei** (e.g. `"5000000000000000000"` = 5 MOR) |
| 4 | `timestamp` | number | Unix time in **milliseconds** |
| 5 | `bidid` | string | Provider bid ID from marketplace (bytes32 hex) |

**Signature:** Keccak256 hash of the JSON-serialized unsigned params (fields 1-5 in the order above), signed with the consumer's wallet private key. Prepended as `signature` field in the final message.

#### Response (Success)

```json
{
  "id": "<request-id>",
  "result": {
    "approval": "<bytes>",
    "approvalSig": "<65-byte signature>",
    "providerPubKey": "<uncompressed secp256k1 pubkey>"
  }
}
```

| Field | Description |
|-------|-------------|
| `approval` | ABI-encoded: `(bytes32 bidId, uint256 chainId, address user, uint128 timestamp)` |
| `approvalSig` | Provider ECDSA signature over keccak256(approval) |
| `providerPubKey` | Provider's ephemeral public key for ECIES encryption |

#### Response (Error)

```json
{
  "id": "<request-id>",
  "error": {
    "message": "<error-string>",
    "code": 400,
    "data": null
  }
}
```

---

### `session.prompt` — Inference Request

Opens TCP connection #2 (after on-chain `openSession` + 30s cooldown).

#### Signed Params (field order is critical)

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `sessionid` | string | On-chain session ID (bytes32 hex) |
| 2 | `message` | string | **JSON-stringified** OpenAI chat request body |
| 3 | `timestamp` | number | Unix time in **milliseconds** |

#### Response (Success — Plaintext)

Raw JSON matching the AI backend's response format (typically OpenAI chat completion). No envelope.

#### Response (Success — ECIES Encrypted)

Binary blob: `ephemeral_pubkey (65) || IV (16) || ciphertext (N) || HMAC (32)`

ECIES parameters:
- Curve: secp256k1
- KDF: concatKDF (SHA-256, single pass)
- Cipher: AES-128-CTR
- HMAC: HMAC-SHA-256 over `IV || ciphertext` (not just ciphertext)
- Decrypt with: consumer's private key

---

### `session.report` — Close Receipt

Opens TCP connection #3. Consumer requests a provider-signed receipt for clean session close.

#### Signed Params

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `message` | string | Session ID (bytes32 hex) |
| 2 | `timestamp` | number | Unix time in **milliseconds** |

#### Response (Success)

```json
{
  "id": "<request-id>",
  "result": {
    "message": "<ABI-encoded close receipt>",
    "signedReport": "<provider ECDSA signature>"
  }
}
```

#### Close Receipt ABI Encoding

The `message` field contains:

| # | Type | Field | Description |
|---|------|-------|-------------|
| 1 | `bytes32` | sessionId | On-chain session ID |
| 2 | `uint256` | chainId | Base L2 chain ID (8453) |
| 3 | `uint128` | timestamp | Provider timestamp (ms) |
| 4 | `uint32` | tpsScaled1000 | Tokens/sec × 1000, averaged across all prompts |
| 5 | `uint32` | ttftMs | Time-to-first-token (ms), averaged across all prompts |
| 6 | `uint32` | inputTokens | Total input tokens across session |
| 7 | `uint32` | outputTokens | Total output tokens across session |

The provider accumulates per-prompt metrics (TPS, TTFT, tokens) and averages them at report time.

---

## Methods (Extended)

### `network.ping` — Provider Health Probe

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `nonce` | string | Random hex nonce |

#### Response

```json
{
  "nonce": "<echoed-nonce>",
  "version": "<proxy-router build version>",
  "signature": "<provider signature>"
}
```

---

### `agent.get_tools` — Discover Agent Tools

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `sessionid` | string | On-chain session ID |
| 2 | `timestamp` | number | Milliseconds |

#### Response

```json
{
  "message": "<JSON array of tool definitions>",
  "signature": "<provider signature>",
  "timestamp": 1234567890
}
```

---

### `agent.call_tool` — Invoke Agent Tool

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `sessionid` | string | On-chain session ID |
| 2 | `toolname` | string | Tool identifier from `agent.get_tools` |
| 3 | `message` | string | JSON-stringified tool input |
| 4 | `timestamp` | number | Milliseconds |

---

### `session.prompt.stream.start` — Audio Stream Init

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `sessionid` | string | On-chain session ID |
| 2 | `streamid` | string | Client-generated stream identifier |
| 3 | `totalchunks` | number | Total chunks to upload |
| 4 | `filesize` | number | Total file size in bytes |
| 5 | `contenttype` | string | MIME type (e.g. `audio/wav`) |
| 6 | `timestamp` | number | Milliseconds |

---

### `session.prompt.stream.chunk` — Audio Chunk Upload

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `sessionid` | string | On-chain session ID |
| 2 | `streamid` | string | Stream identifier from `.start` |
| 3 | `chunkindex` | number | 0-indexed, must arrive in order |
| 4 | `chunkdata` | string | Base64-encoded chunk data |
| 5 | `timestamp` | number | Milliseconds |

---

### `session.prompt.stream.end` — Audio Stream Process

| # | Field | Type | Description |
|---|-------|------|-------------|
| 1 | `sessionid` | string | On-chain session ID |
| 2 | `streamid` | string | Stream identifier |
| 3 | `audiorequestparam` | string | JSON-stringified request params |
| 4 | `timestamp` | number | Milliseconds |

Triggers inference on the complete audio. Response flows through same path as `session.prompt`.

---

## Error Constants

From `morrpcmessage/mor_rpc.go`:

| Constant | String | Meaning |
|----------|--------|---------|
| `AuthError` | `"Failed to authenticate signature"` | Signature verification failed |
| `OutOfCapacityError` | `"Provider at capacity"` | ConcurrentSlots exhausted |
| `SessionClosedError` | `"Session is closed"` | Session expired or already closed |
| `SpendLimitError` | `"Over spend limit"` | Stake/spend exceeded |

From `controller_morrpc.go`:

| Error | Trigger |
|-------|---------|
| `"unknown method: {method}"` | Method not in dispatch table |
| `"request validation failed"` | Missing required fields |
| `"failed to unmarshal request"` | Malformed JSON |
| `"invalid signature"` | Signature verification fails |
| `"session expired"` | `requestTimestamp >= session.EndsAt * 1000` |
| `"session cannot be loaded"` | Session not in provider's storage |
| `"user not found"` | User address not registered via prior `session.request` |
| `"request cancelled while waiting in queue"` | Per-session semaphore timeout |
| `"streaming session {id} not found"` | Stream not initialized via `.start` |
| `"expected chunk index {N}, got {M}"` | Out-of-order chunk upload |
| `"incomplete stream"` | End called before all chunks received |

---

## Timestamp Validation

The provider validates request timestamps against session expiry:

```
isExpired = (session.EndsAt * 1000) < request.timestamp
```

- No future-timestamp rejection (no skew tolerance)
- No minimum timestamp check
- Timestamp must be uint64 milliseconds

---

## Session as Lock

The on-chain session ID is a capacity lock. The provider enforces one concurrent request per session via `semaphore.NewWeighted(1)` in `session_semaphore.go`. The number of locks a provider accepts is bounded by `ConcurrentSlots` in `models-config.json`.

| What exists | Where enforced | What the consumer sees |
|---|---|---|
| Per-session semaphore (1 concurrent) | Provider: `session_semaphore.go` | Request blocks or times out |
| ConcurrentSlots (max sessions per model) | Provider: `capacity_manager.go` | `"Provider at capacity"` on rejection |
| CapacityPolicy (simple vs idle_timeout) | Provider config | Nothing — session may silently lose its slot after 15min idle |
| Active session count per model | Provider memory | Nothing |

> **⚠️** The consumer stakes MOR to acquire a lock but cannot query lock availability before staking. After acquiring a lock, the consumer cannot query its lock state (active, idle-evicted, position). The provider tracks all of this internally but does not expose it in the protocol.

> **⚠️** With `idle_timeout` policy, a session idle for 15 minutes no longer counts against ConcurrentSlots. The provider may accept a new `session.request` that displaces the idle holder. The idle consumer is not notified.

---

## Provider Configuration (not exposed to consumers)

From `models-config.json`:

| Field | Type | Description |
|-------|------|-------------|
| `modelId` | string (hex32) | Blockchain model ID |
| `modelName` | string | Display name |
| `apiType` | string | `"openai"`, `"prodia-v2"`, `"hyperbolic-sd"`, `"claudeai"` |
| `apiUrl` | string | Backend API URL |
| `apiKey` | string | Backend auth token |
| `concurrentSlots` | int | Max concurrent sessions (0 = unlimited) |
| `capacityPolicy` | string | `"simple"` or `"idle_timeout"` |
| `parameters` | map | Model-specific params (cfg_scale, steps, etc.) |

From `agents-config.json`:

| Field | Type | Description |
|-------|------|-------------|
| `agentId` | string (hex32) | Blockchain agent ID |
| `agentName` | string | Display name |
| `command` | string | Executable path |
| `args` | array | Command arguments |
| `env` | map | Environment variables |
| `concurrentSlots` | int | Max concurrent agent calls |
| `capacityPolicy` | string | Same as models |

> **⚠️** None of these fields are in the TCP protocol, on-chain, or in the HTTP healthcheck response. A consumer choosing a provider from marketplace data has no visibility into backend type, capacity, or configuration.

---

## Timeouts

| Operation | Pistachio Default | Notes |
|-----------|-------------------|-------|
| TCP connect | 10s | Provider endpoint unreachable |
| session.request read | 30s | Approval generation |
| session.prompt read | 90s | AI inference varies by model |
| session.report read | 15s | Receipt signing is fast |
| Overall (3 retries) | 180s | Wraps all attempts |

---

## On-Chain Errors (Diamond Contract)

| Selector | Name | Meaning |
|----------|------|---------|
| `0xe9fb372e` | `SessionAlreadyClosed()` | Session already closed |
| `0x63e209ea` | `SessionStakeTooLow()` | Stake below minimum |
| `0x453ede6a` | `SessionProviderSignatureMismatch()` | Wrong approval signer |
| `0x1de03f33` | `SessionBidNotFound()` | Bid doesn't exist |
| `0x69edda4d` | `SessionApprovalExpired()` | Approval TTL exceeded |
| `0x2e980d14` | `InsufficientRightsForOperation()` | User-signed close rejected |

---

## Cooldown Period

After `openSession` confirms on-chain, the provider needs **≥30 seconds** to index the new session from Base L2 blocks (~2s block time, but provider sync is slower). Prompts sent before sync receive `"session cannot be loaded"`.

---

## Signature Construction

All methods use the same pattern:

1. Serialize unsigned params as JSON (field order per table above)
2. `hash = keccak256(json_bytes)`
3. `signature = ecdsaSign(hash, wallet_private_key)` → 65-byte recoverable signature
4. Prepend `"signature"` field to the signed params JSON

The `signature` field appears FIRST in the final JSON. The remaining fields follow in the same order as the unsigned version.

---

## ECIES Construction (go-ethereum compatible)

```
Encrypt(receiverPubKey, plaintext):
  1. Generate ephemeral secp256k1 keypair (eph_priv, eph_pub)
  2. ECDH: shared = eph_priv * receiverPubKey
  3. KDF: key_material = concatKDF(SHA-256, shared.x, "", 32)
  4. Split: Ke = key_material[0:16], Km = SHA-256(key_material[16:32])
  5. IV = random(16)
  6. ciphertext = AES-128-CTR(Ke, IV, plaintext)
  7. tag = HMAC-SHA-256(Km, IV || ciphertext)  ← IV INCLUDED
  8. output = eph_pub(65) || IV(16) || ciphertext(N) || tag(32)
```

Step 7 HMACs over `IV || ciphertext`, not just `ciphertext`. This matches go-ethereum's implementation but differs from some ECIES libraries.

---

## Full Sequence (Happy Path)

```
Consumer                         Provider                     Diamond (Base L2)
   │                                │                              │
   │── TCP #1: session.request ────▶│                              │
   │◀── approval + sig + pubkey ────│                              │
   │                                │                              │
   │── openSession(stake,approval) ────────────────────────────────▶│
   │◀── SessionOpened(sessionId) ──────────────────────────────────│
   │                                │                              │
   │    [30s cooldown]              │                              │
   │                                │                              │
   │── TCP #2: session.prompt ─────▶│                              │
   │◀── AI response (plain/ECIES) ──│                              │
   │                                │                              │
   │── TCP #3: session.report ─────▶│                              │
   │◀── signed receipt (TPS/TTFT) ──│                              │
   │                                │                              │
   │── closeSession(receipt) ──────────────────────────────────────▶│
   │◀── MOR returned ─────────────────────────────────────────────│
```

---

## Observations

> **⚠️** The capacity manager guards `session.request` at `proxy_receiver.go:419-426`. The consumer has already resolved the endpoint, established TCP, and constructed a signed request before learning the provider is full.

> **⚠️** Provider error responses are unstructured strings. A `"failed to prompt"` error may originate from the provider, its AI backend, or the model itself. The consumer receives one error string for all three sources.

> **⚠️** There is no protocol version field in any request or response. The consumer cannot detect whether a provider is running a compatible protocol version.

> **⚠️** The `network.ping` method returns `version` (the proxy-router build string), but this is not advertised and not part of the session flow.

> **⚠️** Six additional RPC methods exist beyond the session lifecycle (`network.ping`, `agent.get_tools`, `agent.call_tool`, `session.prompt.stream.start/chunk/end`). These are not part of any published consumer-facing spec.

> **⚠️** The session.report close receipt encodes TPS and TTFT metrics averaged across the session. These metrics are submitted on-chain but there is no consumer API to read them back or use them for provider quality scoring.

---

*Source: proxy-router source (Go) + live Morpheus mainnet testing. DRM3 Labs, 2026.*
