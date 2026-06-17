# KI-005: Provider-Signed Report Required for Session Close

**Status:** active
**Severity:** high (locks user MOR in expired sessions)
**First observed:** 2026-04-22
**Affects:** Pistachio reclaim, auto-reclaim, manual close

## Symptom

Closing an expired session reverts with `InsufficientRightsForOperation(address,address)` (selector `0x2e980d14`). The Morpheus Diamond contract rejects the close because Pistachio submits a user-signed receipt instead of a provider-signed `session.report` receipt.

User-visible: "Reclaiming..." hangs, then times out. MOR stays locked in expired sessions. The wallet shows "Reclaim 200 MOR" but clicking does nothing useful.

## Root Cause

**Observed behavior** (not yet verified as a contract upgrade): the Morpheus SessionRouter `closeSession(receipt, signature)` rejects user-signed receipts with `InsufficientRightsForOperation`. The revert data suggests the Diamond expects `ecrecover(receipt_hash, signature) == session.provider`, not the user.

This could be:
- A Diamond facet upgrade that tightened close authorization
- A close path Pistachio was always calling incorrectly but previously succeeded by luck
- A session class or provider that always required provider-signed receipts
- A different facet version on the live Diamond vs what we tested against

**Not yet proven:** We have not diffed the deployed Diamond bytecode or ABI against a known baseline. The behavior is documented from observation, not from verified contract source.

The close path now:
1. Requests `session.report` from the provider via MOR RPC TCP
2. Uses the provider's receipt bytes and signature in `closeSession()`
3. If the provider is uncooperative, classifies the session as locked

## Contract Reference

Morpheus Diamond on Base: `0x6aBE1d282f72B474E54527D93b979A4f64d3030a`
SessionRouter facet source: https://github.com/Lumerin-protocol/Morpheus-Lumerin-Node/tree/main/smart-contracts/contracts/facets/SessionRouter.sol

**TODO:** Verify whether the Diamond was upgraded by diffing the current facet addresses against a known snapshot. `diamondCut` events on Basescan would show any facet swaps.

Error selector: `0x2e980d14` = `InsufficientRightsForOperation(address,address)`

Revert data format:
```
0x2e980d14
0000000000000000000000000000000000000000000000000000000000000000  (zero: no valid signer recovered)
000000000000000000000000<user_address_20_bytes>                    (user who tried to close)
```

## Accounting Impact

Sessions stuck in this state are NOT user-reclaimable. They must be classified as `locked`, not `reclaimable`. The distinction:

| Bucket | Meaning |
|--------|---------|
| `wallet` | Free MOR in the wallet (on-chain balanceOf) |
| `staked` | MOR locked in active (not expired) sessions |
| `reclaimable` | MOR the user CAN reclaim right now (expired AND provider will cooperate) |
| `locked` | MOR in expired sessions where close is blocked (provider uncooperative, contract rejects) |

Showing locked MOR as "reclaimable" is dishonest accounting.

## Fix Applied (v0.12.0)

1. Reclaim operation has a 45-second hard deadline. Remaining sessions are reported as skipped, not hung.
2. Sessions where provider report is unavailable are classified as `locked` in the operation result.
3. Sessions where `closeSession` reverts with `0x2e980d14` are classified as `locked`.
4. The `run_close` path requests `session.report` from the provider via MOR RPC before submitting to the contract.

## What Remains

- UI needs to render the `locked` bucket distinctly from `reclaimable`
- Auto-reclaim should skip known-locked sessions instead of retrying every 5 minutes
- Investigate whether all providers reject user-signed receipts or only some
- Determine if this is a Morpheus contract upgrade or was always the behavior
