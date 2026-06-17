# Session Economics & MOR Staking

> Source of truth: [tech.mor.org/session.html](https://tech.mor.org/session.html)

## TL;DR — How Provider Payment Works

**MOR is collateral, not payment.** When you open a session, your MOR is locked in the Morpheus Diamond contract as a deposit. Providers are paid from the Morpheus protocol's shared funding pool, which is funded by MOR token emissions (inflationary rewards allocated to compute providers). Your locked MOR is returned in full when the session closes normally.

**Your only cost is ETH gas** (~$0.01 per open/close cycle on Base). No MOR is consumed, burned, or deducted per request. The `pricePerSecond` on all current providers is 0, meaning the session duration is determined purely by the stake-to-stipend formula, and provider payment comes entirely from protocol emissions.

**Why does locking MOR give you inference?** The Morpheus protocol allocates 24% of daily MOR emissions to compute providers. Your stake proves you're a real participant (not a DoS vector). The protocol uses the collective staking pool to meter access. In effect, your MOR deposit is your "ticket" — the protocol picks up the tab.

## How This Compares to Paid APIs

Pistachio is not a wrapper around a paid API. It is a fundamentally different economic model:

| | Paid API (OpenRouter, etc.) | Pistachio |
|---|---|---|
| **Per-token cost** | $0.50-$3.00 per 1M tokens | $0.00 |
| **Session cost** | N/A | ~$0.01 ETH gas per open/close |
| **Capital required** | Credit card / prepaid credits | MOR collateral (returned in full) |
| **Capital returned** | No — spent | Yes — 100% on session close |
| **Who pays providers** | You, per token | Morpheus protocol emissions |
| **Lockup duration** | N/A | Minutes to hours per session |
| **Billing model** | Pay-per-use (opex) | Collateral deposit (capex, refundable) |

At scale, this difference is enormous. A workload processing 50M tokens/month on OpenRouter at $0.80/Mtok costs $40/month. The same workload on Pistachio costs a few cents in gas, plus the opportunity cost of locking MOR for the session duration.

## Core Fact: Account MOR by Current Location

Do not infer a user's MOR from the last number the UI displayed. Read the
current chain buckets:

```
total MOR = wallet balance + active sessions + reclaimable expired sessions + hold buckets
```

The wallet balance is `MOR.balanceOf(wallet)`. Active and reclaimable session
stakes are open sessions in the Morpheus Diamond. Hold buckets are the values
returned by `getUserStakesOnHold(wallet, iterations)`.

Historically, `openSession` and `closeSession` transfers do not always net to
zero in the wallet's token-transfer history. The April 22, 2026 gateway RCA saw
50 MOR `openSession` transfers followed by roughly 49.842268 MOR
`closeSession` returns. That difference is not "hidden locked MOR"; if the
current chain buckets are zero, the difference has already been settled by the
contract. Always distinguish current recoverable MOR from historical session
settlement.

## Where Your MOR Can Be

MOR exists in exactly three on-chain places:

| Location | What | How to recover |
|----------|------|----------------|
| **Your wallet** | Spendable `balanceOf(you)` | Already yours |
| **Active in Inference Contract** | Locked in open sessions (`closedAt == 0`) | Wait for expiry, then close |
| **On-hold in Inference Contract** | Early-close penalty queue | Call `withdrawUserStakes` after timelock |

Current recoverable MOR = wallet + active + reclaimable + on-hold. The
consumer node does not custody tokens. Historical settlement deltas are not a
current bucket and cannot be reclaimed by the UI.

## Session Lifecycle

```
1. MOR in your wallet
    ↓
2. Approve + Open (MOR transfers to Inference Contract)
    ↓
3. Session active (stake reserved for inference)
    ↓
    ┌─────────────────────────┬──────────────────────────┐
    │  PATH A: Natural Expiry │  PATH B: Early Close     │
    │  (close after endsAt)   │  (close before endsAt)   │
    │                         │                          │
    │  C-node closes ~1 min   │  User requests close     │
    │  after expiry           │  via API                 │
    │                         │                          │
    │  NO timelock            │  On-hold queue           │
    │  Full stake returned    │  releaseAt = next UTC    │
    │  in same close tx       │  midnight + 1 day        │
    │                         │                          │
    │  → MOR in wallet        │  → withdrawUserStakes    │
    │                         │    after timelock clears  │
    └─────────────────────────┴──────────────────────────┘
    ↓
7. MOR back in your wallet
```

## Why We Never Close Early

Early close triggers a 1-day MOR hold in `userStakesOnHold`. The plan manager lets sessions expire naturally to avoid this. Over-target sessions log "letting expire naturally" instead of being force-closed.

## Stipend Formula

The contract converts stake to session duration:

```
stipend  = (stake * computeBalance) / (totalMORSupply * 100)
duration = stipend / pricePerSecond
endsAt   = openedAt + min(duration, maxSessionDuration)
```

With `pricePerSecond = 0` on current providers, duration is determined purely by the stipend. No MOR is deducted for compute time.

## Session Duration at Current Supply (~42M MOR)

| Stake | Duration | Typical Close Transfer |
|-------|----------|-------------------|
| 10 MOR | ~23 minutes | Usually close to the remaining stake |
| 20 MOR | ~45 minutes | Usually close to the remaining stake |
| 50 MOR | ~2 hours | Observed gateway closes returned ~49.842268 MOR |
| 100 MOR | ~3.8 hours | Depends on close timing and settlement |
| 500 MOR | ~19 hours | Depends on close timing and settlement |

Stake more = longer sessions = fewer open/close cycles = less ETH gas.

## When Closes Fail

The close transaction requires the protocol funding pool to have enough MOR and approval. If the `fundingAccount` is drained or blocked, **no session can close** and sessions stay "active" with MOR locked.

Common stuck states:
- Provider payment pool empty: no sessions can close network-wide
- No ETH for gas on the closing wallet
- Consumer node offline (nobody submits the close tx)
- Session looks open but time has passed: close hasn't been submitted yet

## Contract Functions

| Function | Purpose |
|----------|---------|
| `openSession()` | Lock MOR, start session |
| `closeSession()` | End session, return MOR (instant if expired, on-hold if early) |
| `getUserStakesOnHold(addr, iters)` | Check available + held amounts |
| `withdrawUserStakes(addr, iters)` | Withdraw available MOR from hold |

## How Pistachio Handles This

1. **Plan manager** creates sessions per the staking template.
2. **Natural expiry**: plan lets sessions expire, then reclaims via `closeSession` with a provider-signed `session.report` receipt.
3. **Auto-withdraw**: checks `getUserStakesOnHold` and calls `withdrawUserStakes` if MOR is available.
4. **Session count**: only alive non-expired sessions count toward targets.
5. **UI accounting**: every MOR surface shows wallet, staked, reclaimable, locked, and total from the same store-derived buckets.
6. **Never early-close**: avoids the 1-day on-hold penalty unless the user explicitly requests it.

## Two Access Paths (Morpheus Ecosystem)

| | Pistachio (Native) | API Gateway |
|---|---|---|
| Identity | Wallet only | Email + API key |
| MOR | Stake on-chain | Stripe / crypto credits |
| Privacy | Max (local C-Node) | Centralized |
| TEE verification | Direct (C-Node checks) | Gateway-dependent |
| Intermediary | None | API Gateway operator |
