# Provider Communication Architecture

How Pistachio talks to Morpheus AI providers via the MOR RPC protocol.

## Data Flow

```mermaid
sequenceDiagram
    participant U as User
    participant I as inference/mod.rs (chat)
    participant P as provider/mod.rs (initiate_and_prompt)
    participant M as morrpc/mod.rs
    U->>I: prompt
    I->>P: initiate_and_prompt()
    P->>M: send() [session.request — register pubkey]
    P->>M: send() [session.prompt — send prompt]
    M-->>P: ECIES-encrypted response
    P->>M: decrypt() [ECIES AES-128-CTR]
    M-->>P: plaintext OpenAI JSON
    P-->>I: parse as ChatResponse
    I-->>U: response
```

## ECIES Encryption

Providers encrypt responses using go-ethereum ECIES (secp256k1 + AES-128-CTR + HMAC-SHA256).

**Wire format:** `ephemeral_pubkey (65 bytes) || IV (16 bytes) || ciphertext || HMAC (32 bytes)`

**Key exchange:**
1. Pistachio sends its secp256k1 public key in `session.request`
2. Provider encrypts responses with that key
3. Pistachio decrypts with its private key via ECDH shared secret

**KDF:** NIST SP 800-56 Concatenation KDF with SHA-256. `s1` and `s2` are nil (Morpheus passes `nil, nil` to `ecies.Encrypt`).

**HMAC:** Covers `IV || ciphertext` (the `em` variable in go-ethereum). This matches `messageTag(Km, em, s2)` in `crypto/ecies/ecies.go`.

**Critical:** The HMAC MUST include the IV. This was broken for 90 days (v0.1.0 through v0.12.7) because the IV was accidentally excluded from the HMAC input. Fixed in v0.13.1.

## Provider Endpoint Resolution

Provider endpoints (e.g. `provider.mor.org:3333`) are resolved from on-chain bid data via the marketplace snapshot. Each bid maps a provider address to a model ID, and the provider's registered URL is read from the `ProviderRegistry` facet on the Diamond contract.

**Refresh:** Every 5 minutes (same cadence as marketplace). Also refreshed immediately after session creation. Without periodic refresh, the map goes stale and `get_endpoint()` returns None for online providers, causing "no endpoint" / "Provider Offline" in the UI.

### Provider Address Delegation (v0.19.6)

Morpheus providers can have **two different addresses**:

| Address | Source | Example |
|---------|--------|---------|
| **Marketplace address** | `getActiveProviders()` bids | `0xb399e...` |
| **On-chain session address** | `getSession().provider` field | `0x759701a...` |

These differ when the provider uses delegation or a proxy contract. The marketplace endpoint map is keyed by the marketplace address. After the background chain refresh (every 5 min), the session pool replaces provider addresses with the on-chain version. If these don't match, `get_endpoint()` returns None and inference fails with `no_endpoint`.

**Fix (v0.19.6):** The inference path bridges the gap at chat time. When `get_endpoint(chain_address)` returns None, it looks up the session's `bid_id` in the marketplace, finds the correct provider endpoint, and calls `set_endpoint(chain_address, endpoint)`. The mapping is cached — the bridge fires once per address, then lookups hit the cache. See `src/inference/chat/`.

```
Session pool:  provider = 0x759701a... (from chain)
Endpoint map:  0xb399e... → provider.mor.org:3333 (from marketplace)
Bridge:        bid_id lookup → finds 0xb399e... in marketplace → sets 0x759701a... → provider.mor.org:3333
```

## Circuit Breaker

Per-provider failure tracking in `ProviderClient.health`:
- 10 consecutive failures -> 30s blackout (exponential: 30s, 60s, 120s, 240s, 300s cap)
- Any success resets the counter completely
- State is in-memory only, lost on restart
- `get_endpoint()` returns None during blackout

## Session Init Caching

`session.request` is sent once per session (not per prompt). The provider's pubkey is cached in `ProviderClient.provider_pubkeys`. Subsequent prompts skip `session.request` and send `session.prompt` directly. Re-sending `session.request` on every message causes the provider to re-register keys mid-conversation, creating a race condition where responses are encrypted with a stale key.

## Response Handling

Providers may return ECIES-encrypted data in either the `result.message` field or the `error.message` field:

- **result path:** `send()` returns Ok, caller extracts `result.message`, detects hex, decrypts
- **error path:** `send()` detects ECIES hex in `error.message` (starts with `04`, all hex chars, > 100 chars), passes through as Ok so the caller's decrypt + retry logic can handle it

If decryption fails on the first attempt, `initiate_and_prompt()` retries with a fresh `session.request` key exchange.

## max_tokens

The UI defaults to `max_tokens: 32768`. Many providers' LiteLLM backends reject this (model limits vary: 4096, 8192, etc.). Pistachio strips the 32768 default and sends no `max_tokens`, letting the provider use its own limit. Explicit user values below 32768 are forwarded.

## Bid Quarantine

When a bid is retracted on-chain (`SessionBidNotFound` / `0x1de03f33`) or the provider returns a `providerModelError` (404/400), the bid ID is quarantined for 30 minutes. `find_all_bids_from_cache()` skips quarantined bids. The marketplace snapshot is refreshed immediately so stale bids are cleared.

Pre-flight bid check: before submitting an on-chain transaction, `is_bid_active()` verifies the bid exists. If deleted, fails fast with a clear message. No gas wasted.
