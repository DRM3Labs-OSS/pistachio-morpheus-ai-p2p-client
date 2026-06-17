# Pistachio Accounting Model

**MOR is collateral, not payment.** Every MOR token locked in a session is returned when that session closes. Providers are compensated by Morpheus protocol emissions, not from your stake. The buckets below track where your MOR is at any given moment — it moves between locations, but the total never decreases (except for ETH gas).

Pistachio shows four MOR buckets:

1. **Available** — free MOR in the wallet.
2. **Staked** — MOR locked in active inference sessions.
3. **Claimable** — MOR in expired sessions that can be reclaimed by closing those sessions.
4. **On hold** — MOR in the contract's post-close hold bucket, withdrawable after the hold period.

Total MOR shown in the UI is:

```text
available + staked + claimable + on_hold
```

## Why Wallet and Sessions Are Separate

Wallet balance reads are fast and chain-direct. Session-derived numbers need session lists and expiration logic. Mixing both into `/admin/api/wallet` produced inconsistent totals across pages.

Current rule:

- `/admin/api/wallet` owns balances only.
- `/admin/api/sessions` owns active sessions and staked totals.
- `/admin/api/sessions/expired` owns claimable sessions and claimable totals.

## User-Facing Interpretation

MOR is locked, not spent. If a number disappears from one bucket, it should appear in another bucket after the relevant chain operation settles. If the UI cannot verify a bucket, it should show a loading or degraded state instead of pretending the value is zero.
