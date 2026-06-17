# Pistachio State Machines

A reference to the core finite state machines in Pistachio: every state, every transition, every guard.

## 1. Session FSM

A session is a staked MOR position on the Morpheus Diamond contract. One session = one concurrent inference lane.

```
                    ┌─────────────────────────────────────────┐
                    │                                         │
    openSession()   ▼                                         │
   ┌──────────┐  ┌──────────┐  claim()   ┌──────────┐        │
   │          │  │  ACTIVE   │──────────→│  IN_USE   │        │
   │  (none)  │─→│ cooldown  │←──────────│          │        │
   │          │  │  30s      │ release()  │          │        │
   └──────────┘  └────┬─────┘            └────┬─────┘        │
                      │                       │               │
                      │ expires_at <= now      │ expires_at    │
                      ▼                       ▼               │
                 ┌──────────┐                                 │
                 │ EXPIRED  │                                 │
                 │ claimable│                                 │
                 └────┬─────┘                                 │
                      │                                       │
          ┌───────────┼───────────────┐                       │
          │           │               │                       │
          ▼           ▼               ▼                       │
    ┌──────────┐ ┌──────────┐  ┌──────────┐                  │
    │  CLOSED  │ │  STALE   │  │  LOCKED  │                  │
    │ tx ok    │ │ already  │  │ provider │                  │
    │ MOR back │ │ closed   │  │ won't    │                  │
    └────┬─────┘ └────┬─────┘  │ sign     │                  │
         │            │        └──────────┘                  │
         ▼            ▼                                      │
    ┌──────────────────────┐                                 │
    │    BLACKLISTED       │─────────────────────────────────┘
    │ in closed_blacklist  │  (prevents zombie resurrection
    │ persisted to disk    │   from stale chain data)
    └──────────────────────┘
```

### States

| State | Where it lives | Fields | Entry condition |
|-------|---------------|--------|-----------------|
| ACTIVE | `pool.sessions[model_id]` | `source=Local/Cached, in_use=false, expires_at > now` | `openSession` tx confirmed |
| ACTIVE+COOLDOWN | Same | `source=Local, opened_at + 30s > now` | Just created, provider hasn't synced |
| IN_USE | Same | `in_use=true` | `LaneManager.claim()` during inference |
| EXPIRED | `pool.expired[]` | `expires_at <= now, closed_at == 0` | Time passes |
| CLOSED | Removed from pool | On-chain `closed_at != 0` | `closeSession` tx confirmed |
| STALE | Removed from pool | On-chain `closed_at != 0` but pool had it as expired | Closed by another device or provider |
| LOCKED | `outcome.locked` | Close failed: provider won't sign report | Provider-specific, needs manual intervention |
| BLACKLISTED | `pool.closed_blacklist` (persisted to `.closed_sessions.json`) | Session ID in set | Any close/stale removal |

### Transitions

| From | To | Trigger | Code path |
|------|----|---------|-----------|
| (none) → ACTIVE | `openSession` tx | `routes/sessions/create.rs` → `pool.add_session()` |
| ACTIVE → IN_USE | Inference request | `lane/mod.rs` → `claim()` sets `in_use=true` |
| IN_USE → ACTIVE | Request completes | `lane/mod.rs` → `release()` sets `in_use=false` |
| ACTIVE → EXPIRED | `expires_at <= now` | Background refresh detects, moves to `pool.expired` |
| EXPIRED → CLOSED | `closeSession` tx | `operations/close.rs` → `pool.remove_expired()` + blacklist |
| EXPIRED → STALE | Already closed on-chain | `operations/reclaim.rs` → `pool.remove_expired()` + suppress |
| EXPIRED → LOCKED | Provider report required | `operations/reclaim.rs` → added to `outcome.locked` |
| CLOSED/STALE → BLACKLISTED | Always on removal | `pool.suppress_closed_session()` persists to disk |

### Guards (what prevents bad transitions)

| Guard | Prevents | Code |
|-------|----------|------|
| `SESSION_SYNC_COOLDOWN_SECS` (30s) | Using a session before provider sees it on-chain | `pool.rs` filters from `get_available()` |
| `closed_blacklist` | Zombie resurrection from stale chain cache | `pool.rs` `merge_from()` filters against blacklist |
| `refresh_paused` flag | Background refresh resurrecting sessions during reclaim | `manager.rs` skips `merge_from()` when flag set |
| `in_use` flag | Double-claiming a lane during concurrent requests | `lane/mod.rs` atomics |
| Nonce mutex | Two on-chain txs with same nonce | `CachedNonceManager` per-address lock |

---

## 2. Plan Manager FSM

The auto-staker runs on a 30-second tick loop, comparing actual sessions to plan targets.

```
                 activate_template()
    ┌──────────┐  set_plan + start   ┌──────────┐
    │   IDLE   │────────────────────→│ RUNNING  │
    │ no plan  │←────────────────────│ ticking  │
    └──────────┘     stop()          └────┬─────┘
                                          │
                                    every 30s
                                          │
                                          ▼
                                    ┌──────────┐
                                    │  TICK    │
                                    │ evaluate │
                                    └────┬─────┘
                                         │
                              ┌──────────┴──────────┐
                              │                     │
                              ▼                     ▼
                        actual < target       actual >= target
                              │                     │
                              ▼                     ▼
                        open sessions          do nothing
                        (sequential,           (let excess
                         2s between)            expire)
```

### States

| State | Meaning |
|-------|---------|
| Idle | No plan set, tick loop not running |
| Running | Plan set, tick loop active, evaluating every 30s |
| Paused | Plan set but tick loop skips evaluation |

### Tick evaluation (per model target)

1. GET `/admin/api/sessions` → count active sessions per model
2. GET `/admin/api/wallet` → get available MOR (percentage mode)
3. GET `/inference/api/models` → build name alias map
4. For each target: `delta = target_sessions - actual_sessions`
5. If `delta > 0`: open `delta` sessions sequentially (2s delay between)
6. If `delta <= 0`: do nothing (excess sessions expire naturally)

### Critical: gateway auth

The tick loop calls its own server via HTTP. On gateway deployments with `GATEWAY_REQUIRE_AUTH=true`, the internal reqwest client must include `Authorization: Bearer {GATEWAY_API_KEY}`. Without this, all internal calls return 401 and the plan never executes.

---

## 3. Background Refresh FSM

Runs every 5 minutes (or sooner if a session is about to expire). Loads fresh session data from chain and merges with local pool.

```
    ┌──────────┐
    │  SLEEP   │ (refresh_interval or until next expiry)
    └────┬─────┘
         │ timer fires
         ▼
    ┌──────────┐   refresh_paused == true
    │  LOAD    │──────────────────────────→ skip merge, go back to SLEEP
    │ from     │
    │ chain    │   refresh_paused == false
    └────┬─────┘──────────────────────────→ continue
         │
         ▼
    ┌──────────┐
    │  MERGE   │ pool_write.merge_from(new_pool)
    └────┬─────┘
         │
         ├──→ auto-reclaim (if mode == Auto)
         ├──→ preventive restake (if restake_enabled)
         └──→ catalog refresh
              │
              ▼
         back to SLEEP
```

### merge_from rules

1. Save all `source=Local` sessions (not yet on chain)
2. Replace pool with new chain data
3. Filter active + expired against `closed_blacklist`
4. Re-add Local sessions (always keep local version — it has correct marketplace model_id)
5. If chain confirms a Local session: upgrade source to `Cached`
6. Clean up blacklist: remove IDs that no longer appear in chain data (chain caught up)

### When merge_from goes wrong

The rewritten `merge_from` (v0.22.x) introduced model_id rekeying. Chain-loaded sessions use the on-chain contract model_id. Local sessions use the marketplace bid model_id. These differ. `rekey_by_marketplace()` bridges them but depends on having the bid→model_id mapping available. If the mapping is incomplete, sessions end up under the wrong key.

The provider health probe scans all buckets by session_id (flat scan) so keying doesn't affect finding sessions. But the plan manager and sessions endpoint look up by model name, which depends on correct keying.

---

## 4. Reclaim (Close-Expired) FSM

Closes all expired sessions and returns MOR to wallet.

```
    ┌──────────────┐
    │ GATHER       │ Read pool.expired + chain cache claimable
    │ candidates   │
    └──────┬───────┘
           │
           ▼
    ┌──────────────┐
    │ PREFETCH     │ Parallel TCP calls to providers for reports
    │ reports      │ (15s timeout per report)
    └──────┬───────┘
           │
           ▼
    ┌──────────────┐
    │ CLOSE        │ Sequential on-chain txs (nonce-dependent)
    │ loop         │ For each session:
    │              │   1. Verify on-chain (is it really expired?)
    │ 180s hard    │   2. Get provider report (prefetched or fallback)
    │ deadline     │   3. Submit closeSession tx
    └──────┬───────┘   4. Remove from pool + blacklist
           │
           ▼
    ┌──────────────┐
    │ SETTLE       │ Wait 15s for chain to index closes
    │              │ Refresh chain cache
    └──────┬───────┘
           │
           ▼
    ┌──────────────┐
    │ RESULT       │ closed[], failed[], locked[], stale[]
    │              │ totalReclaimedMor, authoritativeState
    └──────────────┘
```

### Concurrency rules

- Prefetch: fully parallel (no nonce needed)
- Close: strictly sequential (nonces are sequential)
- Background refresh: PAUSED during entire reclaim (prevents zombie resurrection)
- Singleton: only one reclaim operation at a time per wallet (OperationRegistry enforces)

### Per-session close outcomes

| Outcome | What happened | Pool action |
|---------|--------------|-------------|
| Closed | TX confirmed, MOR returned | `remove_expired()` + `add_to_blacklist()` |
| AlreadyClosed | Chain says `closed_at != 0` | `remove_expired()` + `suppress_closed_session()` |
| Failed | TX reverted or provider error | Logged to `outcome.failed`, session stays in pool |
| Locked | `provider_report_required` | Logged to `outcome.locked`, needs manual intervention |
| Skipped | 180s deadline reached | Remaining sessions stay in pool |

---

## 5. Telemetry Write FSM

Every inference, session open/close, and provider health probe is recorded.

```
    caller                   mpsc channel              writer thread
    ┌──────┐   send(event)   ┌──────────┐  recv()     ┌──────────┐
    │ any  │────────────────→│ unbounded│────────────→│ SQLite   │
    │ task │  (never blocks) │ channel  │ (blocking   │ INSERT   │
    └──────┘                 └──────────┘  recv on    └──────────┘
                                           dedicated
                                           OS thread)
```

- `record()` is fire-and-forget: sends to channel, returns immediately
- Writer runs on a dedicated `std::thread` (not tokio) with its own SQLite connection
- Writer connection uses `PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL` for throughput
- Reads (`query()`, `summary()`, `trim()`) use `tokio::sync::Mutex` on a separate read connection
- No blocking mutex on the async runtime — the health prober can fire 15+ concurrent probes without starving health checks

---

## 6. Session Claims FSM (v0.26)

A claim gives one API key exclusive access to one session. Prevents concurrent use of the same session by different consumers (chat, SDK clients, the health prober).

```
    claim(model)
   ┌──────────┐     ┌──────────┐     ┌──────────┐
   │          │     │          │     │          │
   │ UNCLAIMED│────→│ CLAIMED  │────→│ RELEASED │
   │          │     │          │     │          │
   └──────────┘     └────┬─────┘     └──────────┘
                         │
                    idle_timeout
                    expires_at
                         │
                         ▼
                    ┌──────────┐
                    │ EXPIRED  │
                    │(auto-rel)│
                    └──────────┘
```

### Transitions

| From | To | Trigger | Guard |
|------|------|---------|-------|
| UNCLAIMED | CLAIMED | `POST /inference/v1/sessions/claim` | Session active, not expired, not already claimed |
| CLAIMED | RELEASED | `POST /inference/v1/sessions/release` | Caller owns the claim (API key match) |
| CLAIMED | EXPIRED | idle_timeout_secs elapsed since last use | Server-side cleanup |

### Guards

- **One claim per session**: a session can only have one active claim
- **API key ownership**: only the key that claimed can release or use the session
- **InFlightTracker**: one inference request at a time per claimed session (429 if busy)
- **Drop guard**: if the claim holder disconnects, server-side InFlightGuard auto-releases

### Storage

SQLite `claims.db`: claim_id, session_id, model_id, api_key_id, expires_at, idle_timeout_secs, last_used_at, request_count, error_count.

### Source files

`src/session/claims.rs`, `src/session/inflight.rs`, `src/routes/claims.rs`

---

## File index

| FSM | Primary source files |
|-----|---------------------|
| Session | `src/session/pool.rs`, `src/session/types.rs`, `src/session/manager.rs` |
| Plan Manager | `src/plan/manager.rs`, `src/routes/plan.rs`, `src/routes/templates.rs` |
| Background Refresh | `src/session/refresh.rs`, `src/session/manager.rs` |
| Reclaim | `src/operations/reclaim.rs`, `src/operations/close.rs` |
| Telemetry | `src/telemetry_store.rs` |
| Session Claims | `src/session/claims.rs`, `src/session/inflight.rs`, `src/routes/claims.rs` |
