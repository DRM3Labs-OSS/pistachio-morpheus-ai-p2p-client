# KI-004: Provider TCP Session Affinity

**Status:** Resolved into canonical behavior — every inference request opens one TCP connection and sends `session.request` followed by `session.prompt` on that same socket.
**Severity:** Critical — wrong approach causes encrypted garbage responses
**Discovered:** 2026-03-31
**Root cause:** Morpheus provider ties key exchange to TCP connection, not session ID

## Summary

The Morpheus MOR RPC protocol requires `session.request` (key exchange) and `session.prompt` (inference) to be sent on the **same TCP connection**. This is now documented as the canonical current behavior in [../../knowledge/morpheus/mor-rpc.md](../../knowledge/morpheus/mor-rpc.md).

## What Happened

We attempted to optimize by caching which sessions had been initialized and skipping `session.request` on subsequent prompts. This worked for sequential requests (same session, same process), but failed when:

1. The process restarted (new key pair, but provider cached the old one)
2. The prompt was sent on a fresh TCP connection (no key context)
3. The provider returned ECIES-encrypted hex instead of JSON

The response looked like:
```
RPC error: 0460ee5547f1eb37a4d4b78d48a5ea21c01fcbba5efd57deb22bd3d6961070ad...
```

This is a raw ECIES ciphertext — the provider encrypted with the key from a previous `session.request` handshake on a different TCP connection.

## Protocol Behavior (Verified)

```
┌─────────┐          ┌──────────┐
│ Client  │          │ Provider │
└────┬────┘          └────┬─────┘
     │                     │
     │ ── TCP connect ──>  │
     │                     │
     │ ── session.request ──> │  (sends our pubkey, bid_id, signature)
     │ <── approval + provider pubkey ── │  (key exchange done on THIS connection)
     │                     │
     │ ── session.prompt ──>  │  (prompt sent on SAME connection)
     │ <── response (plain JSON) ── │  (because key context is on this socket)
     │                     │
     │ ── TCP close ──>    │
     └─────────────────────┘
```

If you open a NEW TCP connection and send `session.prompt` without `session.request`:
- Provider looks up session by ID
- Finds a cached key from a previous TCP connection
- Encrypts the response with that key
- Client receives ciphertext, not JSON
- Client reports "provider_http_error" with hex blob

## The Rule

**Every inference request MUST send `session.request` + `session.prompt` on the same TCP connection.** There is no way to skip the init. The Go reference node does this on every request.

## What This Means for Performance

- Each inference request = 1 TCP connection with 2 messages (init + prompt)
- Init adds ~100-200ms overhead (key exchange)
- Total per-request: ~1-2s for short prompts, ~3-7s for web search
- This is the same as the Go node's behavior

## What This Means for Concurrency

- Each concurrent request = 1 TCP connection to the provider
- Provider must handle N simultaneous TCP connections for N concurrent requests
- We observed provider.mor.org:3333 hanging on 4+ simultaneous connections (under investigation with Morpheus team — Kyle confirmed 30-40 RPM works on their Go node)
- The hanging may be caused by session.request contention, not TCP limits

## Code Location

- `src/provider/mod.rs` — `initiate_and_prompt()` always uses persistent path
- `src/morrpc/mod.rs` — `initiate_and_prompt_persistent()` sends both on same TCP
- `src/inference/mod.rs` — calls `provider_client.initiate_and_prompt()`

## Related

- KI-001: Dispute closeout MOR drain
- KI-003: Expired sessions shown as staked (fixed v0.5.15)
- Provider concurrency investigation (ongoing with Morpheus team)
