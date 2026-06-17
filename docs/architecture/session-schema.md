# Session State Schema

## Principle

**Chain is the only source of truth.** Every other store is a read cache or optimization hint. If you delete all local state and restart, the system must recover to full correctness within one refresh cycle from chain data alone.

## Data sources (current, v0.26)

### Primary: Chain reads via RPC

```
Chain (Base mainnet)
  ├─ SessionPool (load_from_contracts)    startup + every 5 min
  │    ├─ sessions: HashMap<model_id, Vec<Session>>
  │    ├─ expired: Vec<ExpiredSession>
  │    └─ total / expired_stake
  │
  └─ ChainSessionCache (refresh)          background, every 60s
       └─ EnrichedSnapshot
            ├─ enriched_active[]          sessions with resolved names + endpoints
            ├─ enriched_claimable[]       expired sessions ready to reclaim
            ├─ by_model[]                 grouped for UI display
            └─ accounting (staked, reclaimable, locked)
```

### Secondary: In-process state

| Store | Type | Purpose | Writes | Reads |
|-------|------|---------|--------|-------|
| **SessionPool** | In-process | Active + expired sessions from chain | load_from_contracts, merge_from | Inference (session selection), auto-reclaim |
| **SessionManager** | In-process | Owns the pool, manages background refresh | Background refresh loop | Everything that needs session data |
| **EnrichedSnapshot** | In-process | UI-friendly session view with names + endpoints | ChainSessionCache.refresh() | Sessions page, wallet page, health endpoint |
| **LaneManager** | In-process | Tracks capacity per model, claim/release | Inference claim/release, pool refresh | Inference routing, health endpoint |
| **InFlightTracker** | In-process | One request per session enforced | Inference start/end | Inference (429 if busy) |
| **ClaimStore** | SQLite | Exclusive session claims with API key ownership | Claim/release endpoints | Inference (session selection) |

### Persistence: SQLite

| Table | DB File | Purpose |
|-------|---------|---------|
| **known_closed** | pistachio.db | Skip closed session IDs on chain enumeration |
| **chain_writes** | pistachio.db | Audit log of on-chain transactions (stake, close, withdraw) |
| **claims** | claims.db | Active session claims with API key, expiry, idle timeout |
| **templates** | pistachio.db | Stock + custom staking templates |
| **preferences** | pistachio.db | User preferences (auto_reclaim, plan_enabled, etc.) |
| **telemetry** | pistachio.db | Inference event log (model, latency, tokens, errors) |
| **model_health** | pistachio.db | Model health probe results per model |

## Session lifecycle

```
openSession (on-chain)
  → 30s sync cooldown (SESSION_SYNC_COOLDOWN_SECS)
  → appears in SessionPool as active
  → LaneManager updates capacity
  → available for inference

claim (ClaimStore)
  → exclusive access to one session for one API key
  → InFlightTracker enforces one request at a time
  → release when done (or idle timeout)

expires (ends_at < now)
  → moves to pool.expired
  → auto-reclaim closes on next refresh cycle (if enabled)
  → OR manual reclaim via Reclaim button

closeSession (on-chain)
  → requires provider-signed report (non-dispute)
  → MOR returns to wallet immediately
  → session added to known_closed skip list
```

## Inference flow (v0.26, claim-based)

```
POST /v1/chat/completions
  1. Resolve model → model_id (name mapping from session pool)
  2. If session_id provided: use directly (SDK claim path)
  3. Else: round-robin select available session for model
  4. InFlightTracker.try_acquire(session_id) → 429 if busy
  5. ProviderClient.initiate_and_prompt(session_id, ...)
  6. InFlightTracker.release(session_id)
```

## Nonce management

All on-chain writes (open, close, withdraw, approve) go through
`chain_write_lock` (tokio::sync::Mutex on MorpheusClient). This
serializes nonce assignment across all concurrent callers (plan
manager, reclaim, manual creates, auto-restake).

See `nonce-strategy.md` for details.

## Roadmap: simplify to single session source

The system currently has two parallel session views (SessionPool and
ChainSessionCache/EnrichedSnapshot). Both read from chain but via
different code paths. Long-term, these should be unified into a single
session source that serves both inference routing and UI display.

Stores that could be removed in a unification:
- SessionPool (replaced by EnrichedSnapshot for session selection)
- SessionManager background refresh (replaced by ChainSessionCache refresh)
- ReceiptStore (session_receipts table, tracks locally-created sessions)
- SessionMetaStore (session_meta table, caches model names)

This migration has not been started.
