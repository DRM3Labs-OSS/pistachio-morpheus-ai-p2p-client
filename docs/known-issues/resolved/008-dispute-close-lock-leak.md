# 008: Every Session Close Is a Dispute — 24h MOR Lock Leak

**Status:** RESOLVED — root cause identified, fix designed
**Discovered:** 2026-05-06 during canary lock analysis
**Severity:** High — silently locks MOR for 24 hours on every close
**Impact:** Hundreds of MOR cycling through 24h locks across canary runs

## Symptom

After canary testing, the wallet shows large amounts of MOR in
"Locked" (on-hold). Over multiple runs, locked MOR accumulates.
The MOR eventually returns after 24 hours, but the leak means less
MOR is available for staking at any given time.

Example: after a day of canary testing, 133 MOR was locked vs 148 MOR
available. Nearly half the wallet is in 24h hold.

## Root Cause

**Every session close is a dispute close (closeoutType=1)** because
we never successfully request a provider report (session.report).

The close flow:
```
1. Look up provider endpoint by on-chain provider address
2. Request session.report from provider
3. Provider signs a receipt proving the session was used
4. Close with provider-signed receipt → closeoutType=0 → MOR returns immediately

What actually happens:
1. Look up provider endpoint by on-chain provider address
2. ADDRESS NOT FOUND in our marketplace cache
3. No endpoint → no report → fall back to user-signed receipt
4. Close with user-signed receipt → closeoutType=1 → 24h lock
```

## Why the Address Isn't Found

**The on-chain session has a different provider address than the
marketplace provider we staked with.**

When we stake:
- We talk to `provider.mor.org:3333` (marketplace address `0xb399...`)
- Provider gives us an approval
- We call `openSession` on the Diamond contract with that approval

But the on-chain `SessionOpened` event records the provider address
from the BID, not from the marketplace provider registry. The bid's
provider address may be a different address owned by the same operator.

```
Marketplace provider:     0xb399e0009784bf0eb871e946643c92dc1055e362
On-chain session provider: 0x2492fda36b9c003c53305670b15f371dde2e8b2d
                           0x37630015db493cbd70bbe8612648d8ee70d17805
                           0xcf780c2cfaa80ab23a74423d8386d6f3411991f7
                           ...etc, different for each session
```

Our close code does `get_endpoint(on_chain_provider_address)` which
returns None because we only have the endpoint for `0xb399...` in our
marketplace cache. The other addresses aren't registered anywhere we
look.

## Evidence

From pistachio.log during reclaim:
```
WARN  No provider endpoint for session 0x68fb3065 provider 0x2492fda36b9c003c53305670b15f371dde2e8b2d
INFO  Closing session 68fb3065 with legacy user-signed receipt fallback

WARN  No provider endpoint for session 0x04fc26f8 provider 0x37630015db493cbd70bbe8612648d8ee70d17805
INFO  Closing session 04fc26f8 with legacy user-signed receipt fallback
```

Every single close in the log follows this pattern. Zero
"PROVIDER-signed report" entries. 10/10 closes are dispute closes.

## Impact

- **Immediate:** Every 5 MOR staked in canary is locked for 24 hours
  instead of returning immediately on close
- **Cumulative:** With 20-49 model canary runs, 100-245 MOR is locked
  per run. Multiple runs per day = most of the wallet in 24h hold.
- **Financial:** No MOR is permanently lost (it returns after 24h),
  but availability is severely reduced during active testing
- **Production:** This same issue would affect any production staking
  that opens and closes sessions. Every close leaks into the 24h lock.

## The Fix

**Store the provider endpoint at stake time. Use it at close time.**

When we create a session, we already know the provider endpoint (we
just did `session.request` to it). Store that endpoint in the local
session struct so the close code can use it directly instead of
looking up by the on-chain provider address.

```rust
// At stake time (create.rs):
let local = Session {
    id: session_id,
    provider: provider_addr,         // marketplace address
    provider_endpoint: endpoint,     // "provider.mor.org:3333" ← NEW
    ...
};

// At close time (close.rs):
// Instead of: get_endpoint(&on_chain_provider_address) → None
// Use:        session.provider_endpoint → "provider.mor.org:3333"
```

This is the correct fix because:
1. We DID talk to this provider (it approved the session)
2. The provider HAS the session data (it's the same node)
3. The on-chain address mismatch is a Morpheus protocol detail, not
   our concern — the provider knows the session by ID regardless

## Interim Workaround

Until the fix ships, the canary could:
1. Skip closing sessions (let them expire naturally) — avoids the
   lock but wastes session time
2. Always use the main provider endpoint for report requests,
   regardless of the on-chain address
3. Accept the 24h lock as a testing cost

## Files

- `src/session/types.rs` — add `provider_endpoint: String` to Session struct
- `src/routes/sessions/create.rs` — store endpoint at session creation
- `src/operations/close.rs` — use stored endpoint instead of address lookup
- `src/operations/reclaim.rs` — same fix for batch reclaim
