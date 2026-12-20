# Session Lifecycle

A session is a staked MOR position on the Morpheus Diamond. **One session is one
concurrent inference lane.**

```mermaid
flowchart LR
    stake["STAKE<br/>(openSession)"] --> cooldown["COOLDOWN<br/>~30s"] --> use["USE<br/>(inference)"] --> close["CLOSE<br/>(provider-signed)"] --> ret["MOR RETURNS"]
```

## 1. Stake (openSession)

Lock MOR to open a session with a provider for a model. Pistachio finds the bid in
the marketplace cache, gets a provider approval over TCP (`session.request`),
submits the on-chain `openSession`, extracts the session id from the receipt, and
adds it to the local pool **with the provider endpoint stored** (load-bearing -
see Close, below).

Batch staking opens N sessions as concurrent individual transactions (not
Multicall3). See [blockchain-stack.md](blockchain-stack.md).

## 2. Cooldown (~30s)

After staking, the provider needs time to index the new session from Base blocks.
The session exists in the pool but is excluded from inference selection for
`SESSION_SYNC_COOLDOWN_SECS` (30s). Prompts sent before sync get "session cannot
be loaded". If all sessions are in cooldown, chat reports a cooldown countdown.
"No active session" right after staking is almost always this.

## 3. Use (inference)

The session is available for inference. The provider enforces **one concurrent
request per session** via a per-session semaphore; a second request on the same
session blocks until the first finishes. For concurrency, open more sessions.

Session lifetime scales with stake (the contract converts stake to a stipend and
then to duration). With `pricePerSecond=0` on current providers, no MOR is
consumed for compute time; duration is determined purely by the stipend. The full
stake returns on a normal close (minus a small protocol fee - see
[../security/gotchas.md](../security/gotchas.md)).

## 4. Close & Reclaim — provider-signed report + ~24h hold + auto-withdraw

Let sessions expire naturally instead of pulling them back early. When a session
expires, Pistachio's background **Auto-Reclaim** (or manual Reclaim) settles it
cleanly with a provider-signed `session.report`:

```mermaid
flowchart TD
    a["Session expires naturally"] --> b["Look up stored / marketplace provider endpoint"]
    b --> c["TCP session.report → provider-signed receipt"]
    c --> d["On-chain closeSession(receipt, signedReport) (non-dispute)"]
    d --> e["MOR enters Base Diamond ~24h hold (getUserStakesOnHold)"]
    e --> f["Auto-Withdraw calls withdrawUserStakes → MOR back in liquid wallet"]
```

| Close type | When | On-chain outcome |
|---|---|---|
| `closeoutType=0` (non-dispute) | Provider signed `session.report` | Clean settlement (no dispute); collateral enters ~24h `hold_`, then auto-withdraws to wallet |
| `closeoutType=1` (dispute / early pull-back) | No provider receipt or closed before expiry | Dispute close / wasted remaining time; collateral held ~24h, then `withdrawUserStakes` |

The current Diamond rejects a **user-signed** close with
`InsufficientRightsForOperation(address,address)` (selector `0x2e980d14`), and
places closed collateral into `getUserStakesOnHold` (`hold_`) for ~24 hours even
on clean non-dispute closes (verified live on Base mainnet `2026-12-17`).
Pistachio's background `run_auto_reclaim_pass` handles **both** halves smoothly:
it fetches provider-signed reports to close expired sessions cleanly, and
automatically calls `withdrawUserStakes` whenever `available_ > 0` so unlocked
MOR returns straight to your liquid wallet without manual intervention.

### Why the endpoint is stored at stake time

A provider's **on-chain session address** can differ from its **marketplace
address** (delegation/proxy). The marketplace endpoint map is keyed by the
marketplace address; after a background chain refresh the session pool may hold
the on-chain address, for which `get_endpoint()` returns None. Storing the
endpoint at stake time lets close use it directly. The inference path has a
parallel safeguard: an **endpoint bridge** (`src/inference/phases/send.rs`,
`bridge_endpoint()`) that, when `get_endpoint()` returns None, resolves the
endpoint via the session's `bid_id` in the marketplace and caches the mapping
(fires once per address).

## 5. Reclaim (close expired)

Expired sessions are closed and MOR returned, either automatically on the refresh
cycle (when auto-reclaim is enabled) or manually. Reclaim prefetches provider
reports in parallel, then closes sequentially (nonces are sequential), pauses the
background refresh during the operation (prevents zombie resurrection of
already-closed sessions), and is singleton per wallet via the operation registry.
Per-session outcomes are `closed`, `already-closed` (stale), `failed`, `locked`
(provider won't sign), or `skipped` (deadline reached).

See `src/operations/reclaim.rs`, `src/operations/close.rs`.

## Persistence

Session metadata (model, provider, endpoint, stake) and a closed-session skip
list are persisted to `~/.pistachio/pistachio.db` so the close path can find the
provider endpoint and avoid resurrecting closed sessions across restarts. The
chain remains the source of truth - local stores are caches and write logs. See
[concurrency-and-state.md](concurrency-and-state.md).
