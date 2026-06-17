# Session Claim API

> **Status as of 2026-06-11:** Core API is shipped (v0.22.1): claim/release/mine endpoints (`src/routes/claims.rs`, wired in `src/serve/router.rs`), SQLite ClaimStore (`src/session/claims.rs`), auto-release of idle claims (default 300s), admin list/force-release, claim events. TypeScript client published (`clients/typescript`, v0.3.0 tarball). Rust client: not built. **Implementation difference from the design below:** there is no `X-Pistachio-Claim` request header and no `X-Pistachio-*` response headers — inference resolves a caller's claim implicitly by API key + model (`src/routes/inference.rs`) and bypasses the lane manager when one exists.

Session locking via the SDK is the preferred way to use Pistachio. A client claims a session, gets exclusive access to that lane, and sends one request at a time. The server enforces one in-flight request per session — a second concurrent request returns 429.

The server-select path (no claim, server picks session per-request) exists for backward compatibility and simple use cases. For production workloads with multiple parallel workers, use session locking.

## Problem

20 staked sessions, 1 request/minute throughput. The gateway picks a lane per request — the client has no control over which session it gets, can't pace against a known lane, can't trace per-session, can't stagger workers across providers. Blind-fire routing wastes capacity.

## Design

### Core API (Inference scope)

```
POST /inference/v1/sessions/claim    → lock a lane
POST /inference/v1/sessions/release  → unlock
GET  /inference/v1/sessions/mine     → list my claims
```

These are inference-tier endpoints (not admin). Any API key with inference role can call them.

### Admin API (operator scope)

```
GET  /admin/api/claims               → all active claims across all keys
DELETE /admin/api/claims/:claim_id   → force-release any claim
```

### Claim

```
POST /inference/v1/sessions/claim
Authorization: Bearer pst_...
Content-Type: application/json

{ "model": "qwen3-next-80b" }
```

Response:

```json
{
  "claim_id": "clm_a1b2c3d4",
  "session_id": "0x31b6...",
  "model": "qwen3-next-80b",
  "provider": "provider.mor.org:3333",
  "expires_at": 1747612800,
  "idle_timeout_secs": 300,
  "claimed_at": 1747609200
}
```

- Pistachio finds an available session for that model: not expired, not already claimed, not in_use
- Marks it claimed by this API key
- Returns the real on-chain session ID, provider endpoint, expiry
- If no sessions available: 409 `{ "error": "no_available_sessions", "model": "...", "total": 20, "claimed": 20 }`

### Using a Claimed Session

> **As-built note (2026-06-11):** the header mechanism below was the original design and is NOT implemented. In the shipped code, a request with the same API key + model as an active claim is routed to the claimed session automatically — no header required, and no `X-Pistachio-*` response headers are emitted.

Client sends inference with the session ID:

```
POST /inference/v1/chat/completions
Authorization: Bearer pst_...
X-Pistachio-Claim: clm_a1b2c3d4

{ "model": "qwen3-next-80b", "messages": [...] }
```

Pistachio verifies: claim exists, belongs to this API key, session is still valid. Routes directly to that session — bypasses lane manager entirely.

Response headers:

```
X-Pistachio-Session: 0x31b6...
X-Pistachio-Claim: clm_a1b2c3d4
X-Pistachio-Latency-Ms: 34521
```

### Release

```
POST /inference/v1/sessions/release
Authorization: Bearer pst_...
Content-Type: application/json

{ "claim_id": "clm_a1b2c3d4" }
```

Response: `{ "released": true }`

### Auto-Release

- Pistachio checks claims every 60s
- If `now - last_used_at > idle_timeout_secs` (default 300s / 5min): auto-release
- If session expires on-chain: auto-release, next inference request returns error
- Re-claim is subsecond — just an API call

### My Claims

```
GET /inference/v1/sessions/mine
Authorization: Bearer pst_...
```

```json
{
  "claims": [
    {
      "claim_id": "clm_a1b2c3d4",
      "session_id": "0x31b6...",
      "model": "qwen3-next-80b",
      "provider": "provider.mor.org:3333",
      "expires_at": 1747612800,
      "claimed_at": 1747609200,
      "last_used_at": 1747611500,
      "idle_timeout_secs": 300,
      "requests_count": 47,
      "errors_count": 2
    }
  ]
}
```

### Error on Dead Session

If the underlying session dies (autostaker closed it, chain expiry, provider gone):

```json
{
  "error": {
    "code": "session_expired",
    "message": "Claimed session 0x31b6... has expired",
    "claim_id": "clm_a1b2c3d4",
    "action": "reclaim"
  }
}
```

Client calls claim again. Gets a new session. Continues.

### Unclaimed Requests

Requests WITHOUT `X-Pistachio-Claim` work exactly as today — lane manager picks a session from the unclaimed pool. Backward compatible. Existing clients don't break.

---

## Persistence

SQLite table `session_claims`:

```sql
CREATE TABLE session_claims (
    claim_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL UNIQUE,
    model_id TEXT NOT NULL,
    api_key_id TEXT NOT NULL,
    claimed_at INTEGER NOT NULL,
    last_used_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    idle_timeout_secs INTEGER NOT NULL DEFAULT 300,
    requests_count INTEGER NOT NULL DEFAULT 0,
    errors_count INTEGER NOT NULL DEFAULT 0
);
```

Survives restarts. On boot, Pistachio loads claims from SQLite, validates sessions still exist in pool, releases any that point to dead sessions.

---

## Client SDK

### Auto-generated from OpenAPI

Pistachio already serves `/llms.txt` and has API docs. Add OpenAPI spec for the claim endpoints. Auto-generate:
- TypeScript client (`@drm3/pistachio-client`)
- Rust client (`drm3-pistachio-client`)

Both generated, not hand-written. Live in `clients/` directory in the Pistachio repo for now.

### Wrapper Layer (hand-written, per-language)

Thin wrapper on top of the auto-generated client that handles:
- Claim on init, reclaim on error
- Idle keepalive (optional heartbeat to prevent auto-release)
- Request counting and error tracking
- Graceful shutdown (release all claims)

```typescript
// TypeScript usage
import { PistachioClient } from "@drm3/pistachio-client";

const client = new PistachioClient({
  baseUrl: "https://prod.pistachio.inference.drm3.network",
  apiKey: "pst_...",
});

// Claim a lane
const lane = await client.claim("qwen3-next-80b");

// Use it — client sends X-Pistachio-Claim automatically
const response = await lane.chat({
  messages: [{ role: "user", content: "Summarize this article..." }],
});

// Release when done
await lane.release();
```

```rust
// Rust usage
let client = PistachioClient::new(base_url, api_key);
let lane = client.claim("qwen3-next-80b").await?;
let response = lane.chat(&messages).await?;
lane.release().await?;
```

### Linters / Formatters

- TypeScript: eslint + prettier, configured in `clients/typescript/`
- Rust: cargo fmt + clippy, configured in `clients/rust/`
- Both have their own CI-independent lint configs

### Admin vs Inference

Two API scopes, matching the existing key roles:

| Scope | Key role | Can do |
|---|---|---|
| Inference | `inference` | claim, release, mine, chat/completions |
| Admin | `admin` | All above + list all claims, force-release, manage templates |

rss-ingest uses inference-only. Rob uses admin.

---

## UI Implications

### Session Tracer

Already shows sessions + TCP events. Add:
- "Claims" column on session list: which claim holds this session, which API key
- Filter by claim_id in addition to session_id
- Show claim lifecycle: claimed → N requests → released/expired

### Session Balancer (Stake Plans)

- Show claimed vs unclaimed sessions per model
- If all sessions for a model are claimed, show "fully claimed" status

### API Keys page

- Per-key claim count: "rss-ingest-client: 5 active claims"
- Link to claims list filtered by key

---

## Testing

### Unit

- ClaimStore: claim/release/auto-expire/boot-reload
- Inference routing: claimed session bypasses lane manager, unclaimed goes through normal path
- Error: claim expired session, claim already-claimed session, release nonexistent claim

### Integration (against live Pistachio)

- Claim a session, send 10 requests, verify all hit same session (check TCP log)
- Claim all sessions, verify next claim returns 409
- Let claim idle 5+ min, verify auto-released
- Kill session (close on-chain), verify next request returns session_expired error
- Two API keys claim different sessions, verify isolation

### Client SDK

- TypeScript: claim → chat → release lifecycle
- Rust: same
- Both: reclaim-on-error flow

---

## What Done Looks Like

> Historical plan checklist (boxes were never ticked as work landed). See the Status note at the top of this doc for what actually shipped as of 2026-06-11.

### Phase 1: Core API (Pistachio-side)
- [ ] `src/session/claims.rs` — ClaimStore with SQLite persistence
- [ ] `src/routes/claims.rs` — claim/release/mine/list/force-release
- [ ] `src/inference/chat.rs` — X-Pistachio-Claim routing bypass
- [ ] Response headers on all inference
- [ ] Auto-release background task
- [ ] Boot-time claim validation
- [ ] Tests pass, deploy to prod

### Phase 2: Client SDKs
- [ ] OpenAPI spec for claim endpoints
- [ ] `clients/typescript/` — auto-gen + wrapper
- [ ] `clients/rust/` — auto-gen + wrapper
- [ ] Lint/format configs
- [ ] Published to drm3-releases (npm tarball + crate)

### Phase 3: rss-ingest integration
- [ ] rss-ingest uses TypeScript client
- [ ] N workers, each claims a lane
- [ ] Stagger: workers start 200ms apart
- [ ] Throughput: N requests/min instead of 1
- [ ] Per-worker tracing via claim_id

### Phase 4: UI
- [ ] Claims in Session Tracer
- [ ] Claims in Session Balancer
- [ ] Per-key claim counts in API Keys

---

## Timeline Estimate

| Phase | Effort | Notes |
|---|---|---|
| Phase 1 | 1 session | ClaimStore is a small SQLite module. Routing bypass exists partially. |
| Phase 2 | 1-2 sessions | OpenAPI gen + wrapper. TypeScript first, Rust second. |
| Phase 3 | 1 session | rss-ingest worker refactor. Parallel workers with claims. |
| Phase 4 | 0.5 session | UI additions to existing pages. |
| **Total** | ~4 sessions | |

"Session" = one focused work session with Claude, ~2-4 hours.
