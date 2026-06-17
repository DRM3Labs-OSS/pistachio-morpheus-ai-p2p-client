# Session State Schema

## Principle

**Chain is the only source of truth.** Every other store is a read cache or optimization hint. If you delete all local state and restart, the system must recover to full correctness within one refresh cycle from chain data alone.

## Data sources (current, v0.26)

### Primary: Chain reads via RPC

```mermaid
flowchart TD
    chain["Chain (Base mainnet)"]
    chain --> pool["SessionPool (load_from_contracts)<br/>startup + every 5 min"]
    pool --> p1["sessions: HashMap&lt;model_id, Vec&lt;Session&gt;&gt;"]
    pool --> p2["expired: Vec&lt;ExpiredSession&gt;"]
    pool --> p3["total / expired_stake"]
    chain --> cache["ChainSessionCache (refresh)<br/>background, every 60s"]
    cache --> snap["EnrichedSnapshot"]
    snap --> s1["enriched_active[] — resolved names + endpoints"]
    snap --> s2["enriched_claimable[] — expired, ready to reclaim"]
    snap --> s3["by_model[] — grouped for UI display"]
    snap --> s4["accounting (staked, reclaimable, locked)"]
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

```mermaid
flowchart TD
    o["openSession (on-chain)"]
    o --> o1["30s sync cooldown (SESSION_SYNC_COOLDOWN_SECS)"]
    o1 --> o2["appears in SessionPool as active"]
    o2 --> o3["LaneManager updates capacity"]
    o3 --> o4["available for inference"]
    o4 --> c["claim (ClaimStore): exclusive access to one session for one API key"]
    c --> c1["InFlightTracker enforces one request at a time"]
    c1 --> c2["release when done (or idle timeout)"]
    c2 --> e["expires (ends_at &lt; now): moves to pool.expired"]
    e --> e1["auto-reclaim closes on next refresh cycle (if enabled), or manual reclaim via Reclaim button"]
    e1 --> cl["closeSession (on-chain): requires provider-signed report (non-dispute)"]
    cl --> cl1["MOR returns to wallet immediately"]
    cl1 --> cl2["session added to known_closed skip list"]
```

## Inference flow (v0.26, claim-based)

```mermaid
flowchart TD
    p["POST /inference/v1/chat/completions"]
    p --> s1["1. Resolve model to model_id (name mapping from session pool)"]
    s1 --> s2{"session_id provided?"}
    s2 -->|yes| s2a["use directly (SDK claim path)"]
    s2 -->|no| s2b["round-robin select available session for model"]
    s2a --> s4["InFlightTracker.try_acquire(session_id): 429 if busy"]
    s2b --> s4
    s4 --> s5["ProviderClient.initiate_and_prompt(session_id, ...)"]
    s5 --> s6["InFlightTracker.release(session_id)"]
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
