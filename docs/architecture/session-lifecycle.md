# Session Lifecycle: How Pistachio Manages Morpheus Sessions

**Definitive reference. Updated 2026-05-06 after v0.15.30 provider-signed close fix.**

## The Flow

```mermaid
flowchart LR
    stake["STAKE<br/>~8s"] --> cooldown["COOLDOWN<br/>30s"] --> use["USE<br/>∞"] --> close["CLOSE<br/>~3s"] --> ret["MOR RETURNS<br/>immediate"]
```

### 1. Stake (openSession)

The user stakes MOR to open a session with a provider for a model.

```mermaid
flowchart TD
    a["User clicks Stake (or the plan manager auto-stakes)"]
    a --> b["Find bid in marketplace cache (model to provider + bid ID)"]
    b --> c["TCP to provider: session.request (get approval)"]
    c --> d["On-chain tx: openSession(user, stake, approval, sig)"]
    d --> e["Provider validates, contract locks MOR, emits SessionOpened"]
    e --> f["Session ID extracted from receipt logs"]
    f --> g["Added to local pool with provider_endpoint stored"]
```

**Batch staking (v0.15.22+):** N models stake concurrently. Each gets
its own on-chain tx with a unique nonce from CachedNonceManager.
Provider approvals throttled to 3 concurrent (v0.15.28).
20 models in ~8 seconds.

**Multicall3 does NOT work** for openSession. The Diamond contract
validates `msg.sender == approval.user`. Multicall3's address is
the sender, not the user's. Removed in v0.15.22.

### 2. Cooldown (30 seconds)

After staking, the provider needs time to see the session on-chain
(~2 Base blocks). The session is created locally but marked as
"syncing" for 30 seconds.

### 3. Use (inference)

The session is available for inference. Each session supports 1
concurrent request (provider per-session semaphore). Multiple
sessions = multiple concurrent requests on different models.

Session lifetime: 5 MOR ≈ 10 minutes. The session expires on-chain
after the stipend runs out. MOR is NOT consumed (pricePerSecond=0
on current providers); the full stake returns on close.

### 4. Close (PROVIDER-SIGNED report)

**This is the critical fix from v0.15.30.**

```mermaid
flowchart TD
    a["Close request"]
    a --> b["Look up stored provider_endpoint (set at stake time)"]
    b --> c["TCP to provider: session.report (get signed receipt)"]
    c --> d["Provider signs: session was used, here is my receipt"]
    d --> e["On-chain tx: closeSession(sessionId, providerReport)"]
    e --> f["closeoutType=0 (normal): MOR returns IMMEDIATELY"]
```

**Before v0.15.30:** Every close was a dispute (closeoutType=1)
because the on-chain provider address didn't match our marketplace
address. The close code couldn't find the provider endpoint, fell
back to a user-signed receipt, and the contract locked MOR for 24h.

**The fix:** Store the provider endpoint URL at stake time in the
Session struct. At close time, use that stored endpoint directly
instead of looking up by the on-chain provider address.

### Close Types

| Type | When | MOR Return |
|------|------|-----------|
| closeoutType=0 (normal) | Provider signed the receipt | Immediate |
| closeoutType=1 (dispute) | No provider receipt | 24 hours locked |

## Nonce Management

All on-chain transactions (open, close) use the same wallet with
sequential nonces. Alloy's `CachedNonceManager` assigns nonces
under a per-address mutex.

**Resilience (v0.15.17+):**
- Pre-flight nonce sync before batch operations
- Auto-reset on nonce errors ("nonce too low/high")
- Post-batch reset for clean state
- Manual reset: POST /admin/api/nonce/reset

See `docs/architecture/nonce-strategy.md` for full details.

## Provider Quirks (v0.15.24+)

Some providers register model names on-chain that don't match their
backend. The `provider_quirks` module remaps known broken names at
inference time.

See `src/inference/provider_quirks.rs` for the current table.

## Database Persistence

Session metadata (model name, provider, endpoint, stake) is persisted
to `~/.pistachio/pistachio.db` via the `session_meta_store`. This
survives restarts so the close code can find the provider endpoint
even after a reboot.

## Issues Resolved

| Issue | Root Cause | Fix | Version |
|---|---|---|---|
| Session creation hangs 30-120s | Pool RwLock deadlock during catalog refresh | Scoped write lock | v0.15.19 |
| Multicall3 staking creates no sessions | msg.sender mismatch | Removed, use concurrent individual txs | v0.15.22 |
| Every close locks MOR 24h | Provider address mismatch → no report → dispute | Store endpoint at stake time, call directly | v0.15.30 |
| Nonce drift blocks all txs | CachedNonceManager local counter ahead of chain | Auto-reset on errors, pre/post batch sync | v0.15.17 |
| 11/20 TCP failures in batch | 20 concurrent approvals overwhelm provider | Throttle to 3 concurrent | v0.15.28 |
| `no_endpoint` after 5-min refresh | Provider delegation: chain address ≠ marketplace address. Chain refresh overwrites session provider with on-chain address; endpoint map only knows marketplace address | Bid-id bridge in inference path resolves endpoint via marketplace lookup, caches mapping | v0.19.6 |
