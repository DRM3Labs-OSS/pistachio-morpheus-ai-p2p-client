# KI-006: Auto-Staker Fee Drain

**Status:** active
**Severity:** critical (an unattended auto-staker can slowly drain a wallet)
**Affects:** any wallet with the auto-staker (plan manager) running

## Symptom

Wallet balance steadily decreases over time despite MOR "not being consumed" by
inference. You deposit some MOR, and weeks later the balance is much lower with
no obvious transfers out.

## Root Cause

Each Morpheus session close takes a fee of approximately **0.3% of the stake**
(observed: ~0.158 MOR returned short on a 50 MOR stake — 50.0000 staked,
49.8423 returned).

The auto-staker (plan manager) continuously cycles MOR: stake → session expires
→ provider closes → MOR returns minus fee → auto-staker immediately restakes →
repeat. Across hundreds or thousands of cycles, the per-close fees accumulate.

Example from a run of ~1000 sessions:

- Total staked out: ~9,550 MOR across 1000 stakes
- Total returned: ~9,324 MOR from the Diamond
- Fees consumed: ~157 MOR
- Per-session fee: ~0.158 MOR (50.0000 staked, 49.8423 returned)

The naive assumption that "MOR returns in full because `pricePerSecond=0`" is
**wrong**: the contract takes a fee on close regardless. An auto-staker that
cycles MOR indefinitely will trend the wallet balance toward zero.

## Mitigations

1. **Account for the fee.** Treat each open/close cycle as costing ~0.3% of the
   staked amount, on top of ETH gas.
2. **Stake larger, cycle less.** Fewer restake cycles means fewer fees (and less
   gas). The trade-off is duration vs. fee/gas overhead.
3. **Add a minimum-balance guard.** Stop the auto-staker when the wallet balance
   falls below a threshold so it can never fully drain.
4. **Disable when idle.** Stop the plan manager (`POST /admin/api/plan/stop`,
   persisted via the preferences API) when you are not actively serving
   inference, so it does not cycle MOR for no reason.

## Contract Reference

Morpheus Diamond on Base: `0x6aBE1d282f72B474E54527D93b979A4f64d3030a`

The fee is taken during `closeSession()`. It appears to be a protocol-level fee,
not configurable per-provider. The exact mechanism (percentage of stake, fixed
amount, or derived from the staking factor) needs verification against the
SessionRouter facet source.
