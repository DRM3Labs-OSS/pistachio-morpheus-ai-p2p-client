# Wallet Accounting

Status: chain-direct. All accounting reads come from Base-chain contracts via RPC (since v0.20.7).

## Architecture

`/admin/api/wallet` returns top-level balance fields plus a nested `accounting` object derived from direct chain reads. The UI reads `accounting` when present; the legacy stitched-endpoint path (wallet + sessions + expired) is fallback only.

## Canonical Accounting Object

The `accounting` field in `/admin/api/wallet` carries:

| Field | Meaning |
|---|---|
| `wallet_mor` | Free MOR in the wallet (chain `balanceOf`) |
| `staked_mor` | MOR locked in active sessions |
| `reclaimable_mor` | MOR in expired sessions the user can close now |
| `locked_mor` | MOR in 24h contract hold after close |
| `total_mor` | wallet + staked + reclaimable + locked |
| `partial` | True if the chain cache could not classify all sessions |
| `as_of_block` | Block number of the accounting snapshot |

Source: direct chain reads via `ChainSessionCache` in the Rust SDK.

## Top-Level Balance Fields (legacy, still present)

| Field | Source |
|---|---|
| `mor` | Chain `balanceOf(wallet)` |
| `eth` | Chain `eth_getBalance(wallet)` |
| `mor_on_hold_withdrawable` | Chain `get_user_stakes_on_hold` |
| `mor_on_hold_locked` | Chain `get_user_stakes_on_hold` |

These remain for backward compatibility. New UI code reads `accounting`.

Every UI surface that presents MOR accounting should render the same four
current buckets from the nested `accounting` object when present:

```
total MOR = wallet + staked + reclaimable + locked
```

`wallet`, `staked`, `reclaimable`, and `locked` should all come from
`/admin/api/wallet.accounting` when it is present. `/admin/api/sessions` and
`/admin/api/sessions/expired` are detail views; they must not override the
bucket totals with a different number. Historical open/close settlement deltas
are not a current bucket.

## Current State

Pistachio reads all session and accounting data directly from Base-chain contracts via RPC — there is no off-chain index or external service in the accounting path. The chain-session cache paginates `getUserSessions` directly, classifying newest sessions first so deadline-limited partial snapshots keep currently open or expired sessions.

Writer consolidation has started. Manual close is now owned by `operations::close::run_close`, wallet withdraw is owned by `operations::withdraw::run_withdraw`, reclaim is owned by `operations::reclaim::run_reclaim`, and preventive restake calls `operations::stake::run_auto_restake`. Duplicate reclaim starts are gated by the operation registry per wallet. Session-manager background refresh no longer owns chain-write bodies directly.

The active v0.12 slice also adds `wallet::ChainSessionCache`, a process-local direct-chain cache for session accounting. It publishes only if no write invalidated its generation during refresh. `/admin/api/sessions`, `/admin/api/sessions/expired`, and `/admin/api/models` consume it when warm.

For long-lived gateway wallets, `getUserSessions` can return thousands of
historical ids and `getTotalSessions` is not a reliable shortcut. The chain
cache paginates `getUserSessions` directly, then classifies newest ids first so
deadline-limited partial snapshots keep the currently open or expired sessions
instead of spending the whole budget on old closed history. If a route sees a
partial snapshot with no active and no claimable sessions, it forces a bounded
foreground refresh instead of trusting the empty partial cache.

Pistachio has no external service dependencies for startup or accounting. All data comes from direct chain reads.

Close/reclaim writes must use provider-signed close receipts. `operations::close::run_close` and `operations::reclaim::run_reclaim` resolve the session provider from the local pool, chain-session cache, or direct `getSession()` read, request `session.report`, and only then call `closeSession`. The old user-signed fallback is not a valid reclaim path on current Diamond deployments; it reverts as `InsufficientRightsForOperation(address,address)` (`0x2e980d14`).

## Receipt Store Rule

Local receipts are durable write logs. They are useful for recovery and reconciliation, but they are not a final accounting source.

### Keying (as of v0.11.21)

Each receipt row has two identifying columns:

- `session_id` (PK): the tx hash of the open tx for locally-opened sessions; the chain session id for rows inserted by the legacy reconciler path (pre-v0.11.21, pre-merge).
- `chain_session_id` (nullable, unique partial index): the real chain session id. Populated for every row after migration, set by the reconciler on new local opens once the `SessionOpened` event is observed.

The receipt API exposes two explicit lookup helpers, `get_by_tx_hash` and `get_by_chain_session_id`. There is no ambiguous "get" — callers choose by the id they hold.

`record_close` is keyed by `chain_session_id`, which is the id both the UI path and the reconciler path have in hand at close time.

### Migration (v0.11.21)

First launch of v0.11.21 runs a `PRAGMA user_version`-gated migration that:

1. Adds the `chain_session_id` column (ALTER TABLE) and a unique partial index `chain_session_id WHERE NOT NULL`.
2. Merges paired rows where the reconciler previously inserted a sparse duplicate for a locally-opened session: lifts the sparse row's PK (the chain session id) onto the rich local row's `chain_session_id`, deletes the sparse twin.
3. Backfills `chain_session_id` from the PK for cross-device reconciler-only rows that have no local twin.

The migration is idempotent and wrapped such that a failure leaves `user_version` at 0 for a later retry.

Real-DB rehearsal on the canonical field-report wallet went `1728` rows pre-migration → `1035` rows post-migration (`693` paired merges + `342` cross-device rows backfilled); every surviving row has `chain_session_id` populated.
