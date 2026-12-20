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

## Zero-Cost Base RPC Architecture (`src/rpc/`)

Pistachio is engineered to stay fully synced and handle staking, session closes,
and marketplace discovery on **zero-cost public Base RPCs** without requiring
Alchemy or any paid RPC plan:

1. **10 empirically-verified free Base mainnet peers** (`DEFAULT_RPC_ENDPOINTS`
   in `src/rpc/pool.rs`), with dead/broken public hosts removed and all free
   peers placed at equal priority (`max_rps: 4`, `max_in_flight: 2` per peer ->
   up to ~40 RPS / 20 concurrent calls aggregate) so traffic spreads cleanly
   across providers instead of hammering one endpoint into HTTP 429.
2. **Capability-aware routing** (`src/rpc/bridge/mod.rs`): endpoints that
   rate-limit or block `eth_getLogs` (e.g. `mainnet.base.org`, `nodies.app`,
   `blastapi.io`, `merkle.io`) omit `RpcCapability::EthGetLogs` so log
   reconciliation automatically routes only to full-surface free peers
   (`publicnode`, `drpc`, `1rpc`, `tenderly`, `blockpi`, `thirdweb`).
3. **Process-wide shared pool + live reload**: one shared `drm3-rpc-pool`
   instance preserves learned backoff/cooldown health across all background
   loops and reloads immediately on `PUT /admin/api/rpc`.
4. **Read-through TTL cache + singleflight coalescing** (`src/rpc/cache.rs`):
   - `eth_chainId` cached 24h (`0x2105` is constant)
   - `eth_blockNumber` / `eth_gasPrice` / `eth_feeHistory` cached 2s (1 Base block)
   - `eth_getBalance` / `balanceOf` / `getUserStakesOnHold` cached 8s (invalidated immediately on any chain write)
   - `getModel` (300s) & `getBid` (120s) cached across refreshes
   - Concurrent identical calls coalesce onto a single upstream HTTP request
5. **Multicall3 read batching (~98% RPC demand reduction)**:
   - **Marketplace sync** (`src/contracts/marketplace/multicall.rs`, `src/marketplace/cache.rs`): batches `getProvider`, `getProviderActiveBids`, `getBid`, and `getModel` into ~10 Multicall3 `aggregate3` calls instead of ~800 sequential calls.
   - **Session sync** (`src/contracts/diamond/sessions.rs`): batches up to 100 `getSession` reads AND all open-session `getBid` lookups via Multicall3, while skipping known-closed sessions on disk.
   - **Wallet balances** (`src/contracts/balance.rs`): fetches `getEthBalance`, `balanceOf`, and `getUserStakesOnHold` in **1 single Multicall3 call**.
   - **Event reconciler** (`src/session/reconcile.rs`): combines `SessionOpened` and `SessionClosed` into **1 single `eth_getLogs`** call using a topic0 OR-filter.
6. **Pool-backed Alloy transport for reads AND writes** (`src/rpc/alloy_transport.rs`):
   both `ContractClient` and `SigningContractClient` route every Alloy RPC call
   (`eth_chainId`, `eth_estimateGas`, `eth_getTransactionCount`, `eth_feeHistory`,
   `eth_sendRawTransaction`, `eth_getTransactionReceipt`) through the shared
   multi-RPC pool + cache, preserving real EVM revert payloads while failing
   over automatically on HTTP 429/5xx and treating `"already known"` retries on
   `eth_sendRawTransaction` as idempotent success.
7. **Local cached JSON-RPC proxy** (`pistachio rpc-proxy --listen 127.0.0.1:8545`,
   `src/rpc/proxy.rs`): exposes the same free multi-RPC peer pool + cache over
   HTTP JSON-RPC 2.0 (single + batch + `/health`) for provider nodes or external tools.

Override with custom endpoints anytime via `BASE_RPC_URLS` or **Settings > RPC**;
verified free peers remain appended at a lower failover tier so a single
rate-limited custom endpoint never stalls reads or writes.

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

## Batch staking is concurrent individual txs - NOT Multicall3

To open N sessions, Pistachio fires N individual `openSession` transactions
concurrently (`futures::future::join_all`, `src/routes/sessions/batch.rs`).
`CachedNonceManager` assigns them sequential nonces; they mine in 1-2 Base blocks.

**Multicall3 is deliberately not used for writes.** The SessionRouter validates
`msg.sender == approval.user`. Through Multicall3, `msg.sender` is the Multicall3
contract, so every inner `openSession` reverts - silently, because the outer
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
   for close - see [session-lifecycle.md](session-lifecycle.md)).

## The closeSession flow

1. Request a provider-signed `session.report` over TCP (short timeout).
2. On-chain `closeSession(sessionId, providerReport)`:
   - With the report → `closeoutType=0` (normal): MOR returns same block.
   - Without it → `closeoutType=1` (dispute): MOR held ~24h.
3. Local cleanup; add the id to the closed-session skip list.

See `src/operations/close.rs` and `src/operations/reclaim.rs`.
