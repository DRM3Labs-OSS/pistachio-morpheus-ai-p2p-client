# KI-001: Dispute Closeouts and the MOR Hold Mechanism

**Status:** Active
**Severity:** Informational (no MOR loss; behavior is confusing, not destructive)

## Symptoms

1. Wallet MOR balance appears to fall sharply after repeated session churn
2. Dashboard shows staked sessions but wallet reports "staked: 0, claimable: 0"
3. Expired sessions remain visible in the dashboard/chat as "staked" even though
   they are expired
4. Chat returns "no active session" despite sessions appearing in the UI
5. The plan manager logs "insufficient MOR" and skips all models

## What this is

A session that is force-closed by the provider closes with `closeoutType=1`
(dispute) instead of `closeoutType=0` (normal). This happens most often when a
session is opened but no inference is ever sent against it: some providers
interpret an idle session as abandonment and dispute it.

**MOR is NOT lost on dispute.** On-chain inspection of a disputed session
(for example a 30 MOR stake closed with `closeoutType=1`) shows:

- `providerWithdrawnAmount` near 0 — the provider claims only the small amount
  of compute actually used
- The remaining stake enters the contract's 24h hold mechanism (the same path
  as an early close)
- The SDK's auto-withdraw (every 5 min) calls `withdrawUserStakes()`, which
  returns held MOR to the wallet once the hold clears

**The cycle that looks alarming:** plan opens a session → provider disputes it →
MOR enters the 24h hold → auto-withdraw returns the MOR → plan immediately
re-stakes → provider disputes again → repeat. Each cycle the provider may take a
tiny compute charge (observed: ~0.006 MOR on a ~1.9 MOR session). Over hundreds
of disputes the small charges accumulate, which can look like a large drain even
though the bulk of every stake comes back.

Per [session economics](../../knowledge/morpheus/session-economics.md): sessions
closed after natural expiry return MOR immediately. Sessions closed early or
disputed enter the hold mechanism and then must be withdrawn via
`withdrawUserStakes()`.

## What We Don't Know

- Why some providers dispute sessions that are not actively being used
- Whether this is intended Morpheus protocol behavior or a provider-side policy
- The exact per-dispute compute charge across different stake sizes

## Open Questions

1. **Why do providers dispute idle sessions?** If a session is open but no
   prompts are sent, the provider may treat it as abandonment and force-close.
   This needs confirmation from the Morpheus protocol spec.
2. **Should the SDK close sessions proactively?** If the SDK detects no inference
   activity on a session, closing it normally (`closeoutType=0`) before the
   provider disputes would avoid the hold cycle entirely.

## Related

- The SDK previously allowed confusing displays where wallet, staked, claimable,
  and locked MOR appeared on different pages with different totals. The UI now
  uses one shared four-bucket display wherever MOR accounting is shown.
