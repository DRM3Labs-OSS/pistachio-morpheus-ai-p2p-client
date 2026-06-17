# Blockchain Stack

How Pistachio reads from and writes to the Morpheus contracts on Base.

## Contracts (Base mainnet)

| Contract | Address | Purpose |
|---|---|---|
| Morpheus Diamond / SessionRouter | `0x6aBE1d282f72B474E54527D93b979A4f64d3030a` | Open/close sessions, enumerate user sessions, read session state, withdraw held stakes. |
| MOR token (ERC-20) | `0x7431aDa8a591C955a994a21710752EF9b882b8e3` | Token staked into sessions. |

Chain id is `8453` (Base). Addresses are defined in `src/contracts/mod.rs` (with
config defaults in `src/config/`).

### The Diamond (EIP-2535)

The Morpheus protocol uses the EIP-2535 Diamond pattern: one contract address
delegates calls to facets (SessionRouter, Marketplace, ProviderRegistry,
ModelRegistry) by function selector. Pistachio calls the single Diamond address
for everything; the Diamond routes each call to the right facet.

> The Diamond is upgradeable and facets can be swapped without notice. Behavior
> has changed under us before (provider-signed close became required). If a
> previously-working contract call starts reverting, suspect a facet upgrade.

### Functions Pistachio uses

| Function | For |
|---|---|
| `balanceOf` / `allowance` / `approve` (MOR token) | Balance, approval checks, MOR approval before staking. |
| `openSession(...)` | Open a staked inference session. |
| `closeSession(receipt, signature)` | Close a session and return MOR. |
| `getUserSessions(wallet, offset, limit)` | Enumerate a wallet's session ids. |
| `getSession(sessionId)` | Read session state (bucket as active / claimable / closed). |
| `getUserStakesOnHold(wallet, iters)` | Read post-close hold buckets. |
| `withdrawUserStakes(wallet, iters)` | Withdraw held MOR after the timelock. |

## Reads: the RPC failover pool

All reads go through `crates/base-rpc/`, a vendored resilient pool. It cycles
across free public Base endpoints (e.g. llamarpc, publicnode, drpc) with
per-endpoint health and backoff, first-success-wins. No paid account is required.
Override with a private endpoint via `MORPHEUS_RPC_URL` for production reliability;
on rate-limit (429) the pool auto-rotates.

## Writes: alloy + nonce management

Writes (`openSession`, `closeSession`, `approve`, `withdrawUserStakes`) are built,
signed (secp256k1), and sent with [alloy](https://github.com/alloy-rs/alloy). The
signing stack lives in `src/contracts/signing/`.

### Nonce strategy

Each transaction uses the next sequential account nonce. Pistachio uses alloy's
`CachedNonceManager`: it reads the on-chain nonce once, then increments locally
under a per-address mutex. This makes concurrent staking fast (N nonces assigned
in ~1ms, all txs hit the mempool together).

**The risk:** if a tx is dropped between nonce assignment and mining, the local
counter runs ahead of chain and subsequent txs stall ("nonce too high"). Pistachio
recovers automatically: any tx error containing nonce strings ("nonce too low",
"nonce too high", "replacement transaction underpriced") triggers
`auto_reset_nonce_on_error` → `reset_signing_client`
(`src/client/signing.rs`), which reconstructs the client and re-reads the nonce
from chain. A manual escape hatch exists at `POST /admin/api/nonce/reset`.

All on-chain writes are serialized through a single chain-write lock on the
client, so nonce assignment is consistent across all concurrent callers (plan
manager, reclaim, manual creates, auto-restake).

## Batch staking is concurrent individual txs — NOT Multicall3

To open N sessions, Pistachio fires N individual `openSession` transactions
concurrently (`futures::future::join_all`, `src/routes/sessions/batch.rs`).
`CachedNonceManager` assigns them sequential nonces; they mine in 1-2 Base blocks.

**Multicall3 is deliberately not used for writes.** The SessionRouter validates
`msg.sender == approval.user`. Through Multicall3, `msg.sender` is the Multicall3
contract, so every inner `openSession` reverts — silently, because the outer
multicall succeeds with `allowFailure: true` and 0 sessions created. The code is
kept as a documented postmortem in `src/contracts/multicall.rs` (no executable
batch-open path).

## The openSession flow

1. Find the bid in the marketplace cache (provider address, model id, price).
2. TCP `session.request` to the provider → approval bytes + provider signature.
3. On-chain `openSession(user, stake, approval, sig)`; contract validates the
   approval, locks the MOR, emits `SessionOpened`. Parse the session id from the
   receipt logs.
4. Add the session to the local pool, **storing the provider endpoint** (needed
   for close — see [session-lifecycle.md](session-lifecycle.md)).

## The closeSession flow

1. Request a provider-signed `session.report` over TCP (short timeout).
2. On-chain `closeSession(sessionId, providerReport)`:
   - With the report → `closeoutType=0` (normal): MOR returns same block.
   - Without it → `closeoutType=1` (dispute): MOR held ~24h.
3. Local cleanup; add the id to the closed-session skip list.

See `src/operations/close.rs` and `src/operations/reclaim.rs`.
