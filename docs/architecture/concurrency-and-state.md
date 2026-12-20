# Concurrency, Lanes & State

How Pistachio routes concurrent inference, where state lives, and the core state
machines.

## Sessions as lanes

**One session is one concurrent request lane.** The provider enforces one
in-flight request per session (a weight-1 semaphore keyed by session id); a second
request on the same session blocks. Concurrency therefore comes from holding
multiple sessions, not from one session.

Pistachio enforces the same invariant locally with an in-flight tracker (a second
concurrent request on a busy session returns 429) so it never sends two prompts
down one lane.

> Caveat: N sessions on-chain does not mean a provider can serve N concurrent
> prompts. The real ceiling is the provider's backend, which is opaque. See
> [../security/gotchas.md](../security/gotchas.md).

## The claim API

For parallel workloads a client can **claim** a lane: one API key gets exclusive
access to one session, sends one request at a time, and gets a stable, traceable
session. The server-select path (no claim, server picks a session per request)
still works for simple cases.

```
POST /inference/v1/sessions/claim    - lock a lane (body: { "model": "..." })
POST /inference/v1/sessions/release  - unlock
GET  /inference/v1/sessions/mine     - list my claims
```

Inference resolves a caller's claim **implicitly** by API key + model and routes
to the claimed session, bypassing the lane manager - there is no request header.
Idle claims auto-release (default 300s). Claims are persisted in SQLite and
revalidated on boot (claims pointing at dead sessions are released). Admin can
list and force-release any claim (`/admin/api/claims`). Source: `src/session/claims.rs`,
`src/session/inflight.rs`, `src/routes/claims.rs`.

## Where state lives

**The chain is the only source of truth.** Every local store is a read cache, a
routing optimization, or a durable write log. Delete all local state and restart,
and the system recovers from chain within one refresh cycle.

### In-process (lost on restart)

| Store | Purpose |
|---|---|
| Session pool / manager | Active + expired sessions loaded from chain; background refresh. |
| Lane manager | Per-model capacity; claim/release routing. |
| In-flight tracker | One request per session (429 if busy). |
| Provider client health | Per-provider circuit breaker (see below). |

### SQLite (`~/.pistachio/`)

| Table / DB | Purpose |
|---|---|
| `pistachio.db` - closed-session skip list | Don't resurrect closed sessions from stale chain reads. |
| `pistachio.db` - chain-writes log | Audit of on-chain txs (stake, close, withdraw). |
| `pistachio.db` - templates / preferences / telemetry / model-health | Staking templates, user prefs, inference event log, health probes. |
| `claims.db` - session claims | Exclusive lane claims by API key. |
| `keys.db` - gateway keys | Bearer API keys (gateway mode). |

> Because session pool, lane manager, and operation registry are in-memory,
> **Pistachio must run as a single instance per wallet.** Multiple instances
> split-brain.

## Circuit breaker

`src/provider/client.rs` tracks consecutive failures per provider. After a
threshold of consecutive failures (currently 50) the endpoint is blacked out with
exponential backoff capped at 300s; any success resets the counter. State is
in-memory only. A separate hardcoded blocklist
(`src/provider/types.rs::is_provider_blocked`) drops known-bad endpoints outright.

## RPC failover

Reads go through the `drm3-rpc-pool` crate (crates.io): a pool over free public Base endpoints with
per-endpoint health, backoff, and first-success-wins dispatch. On 429 it
auto-rotates. Override with `BASE_RPC_URLS` for a private endpoint. RPC config
and health are exposed under `/admin/api/rpc*`.

## Core state machines (FSMs)

### Session

`ACTIVE` (with a ~30s cooldown sub-state) → `IN_USE` (claimed) → back to `ACTIVE`
on release → `EXPIRED` when `expires_at <= now` → `CLOSED` (tx confirmed, MOR
back) / `STALE` (already closed elsewhere) / `LOCKED` (provider won't sign). Closed
and stale sessions are blacklisted (persisted) to prevent zombie resurrection from
stale chain cache. Guards: the 30s cooldown, the closed blacklist, an
`in_use` flag, and the nonce mutex.

### Plan manager (auto-staker)

A ~30s tick loop compares actual sessions to the plan's per-model targets and opens
sessions when actual < target; over-target sessions are left to expire naturally
(never early-closed, to avoid the ~24h hold). On gateway deployments the loop must
authenticate to its own server (`Authorization: Bearer` with the gateway key) or
all internal calls 401 and the plan never runs.

### Background refresh

Every ~5 min (sooner before an expiry) it loads fresh chain session data and merges
it into the pool: local-only sessions are preserved, active/expired are filtered
against the closed blacklist, and confirmed local sessions are upgraded. Refresh is
**paused** during a reclaim operation to avoid resurrecting closing sessions.

Source files: `src/session/pool.rs`, `src/session/manager.rs`, `src/plan/manager.rs`,
`src/operations/reclaim.rs`.
