# Session Claim API

> **As-built.** Claim/release/mine endpoints (`src/routes/claims.rs`, wired in
> `src/serve/router.rs`), SQLite ClaimStore (`src/session/claims.rs`), auto-release
> of idle claims (default 300s), and admin list/force-release (`src/routes/claims_admin.rs`)
> are all implemented. Inference resolves a caller's claim **implicitly** by API key +
> model (`src/routes/inference.rs`) and bypasses the lane manager when a claim exists —
> there is no `X-Pistachio-Claim` request header and no `X-Pistachio-*` response headers.

A claim gives one API key exclusive access to one session lane. The client claims a
session, gets exclusive access to that lane, and sends one request at a time. The server
enforces one in-flight request per session — a second concurrent request returns 429.

The server-select path (no claim, server picks a session per request) still works for
backward compatibility and simple use cases. For parallel workloads, claim a lane per
worker so each worker has a stable, traceable session.

## Endpoints

### Inference scope

Any API key with the `inference` role can call these:

```
POST /inference/v1/sessions/claim    — lock a lane
POST /inference/v1/sessions/release  — unlock
GET  /inference/v1/sessions/mine     — list my claims
```

### Admin scope

```
GET    /admin/api/claims             — all active claims across all keys
GET    /admin/api/claims/events      — claim event stream
DELETE /admin/api/claims/:claim_id   — force-release any claim
```

## Claim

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

- Pistachio finds an available session for that model: not expired, not already claimed,
  not in_use.
- Marks it claimed by this API key.
- Returns the real on-chain session ID, provider endpoint, and expiry.
- If no sessions are available: `409 { "error": "no_available_sessions", "model": "...", "total": 20, "claimed": 20 }`.

## Using a claimed session

Send inference as normal with the same API key and model. A request whose API key + model
matches an active claim is routed to the claimed session automatically — no header
required. Pistachio verifies the claim is still valid and routes directly to that session,
bypassing the lane manager.

```
POST /inference/v1/chat/completions
Authorization: Bearer pst_...

{ "model": "qwen3-next-80b", "messages": [...] }
```

Requests from a key that holds no claim for the model fall through to the lane manager,
which picks a session from the unclaimed pool. Backward compatible.

## Release

```
POST /inference/v1/sessions/release
Authorization: Bearer pst_...
Content-Type: application/json

{ "claim_id": "clm_a1b2c3d4" }
```

Response: `{ "released": true }`

## Auto-release

- Pistachio checks claims periodically.
- If `now - last_used_at > idle_timeout_secs` (default 300s / 5 min): auto-release.
- If the session expires on-chain: auto-release; the next inference request returns an error.
- Re-claiming is a single API call.

## My claims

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

## Error on dead session

If the underlying session dies (autostaker closed it, chain expiry, provider gone), the
next request returns:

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

Call claim again to get a new session and continue.

## Persistence

SQLite table `session_claims` (`src/session/claims.rs`):

```sql
CREATE TABLE IF NOT EXISTS session_claims (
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

Claims survive restarts. On boot, Pistachio loads claims from SQLite, validates the
sessions still exist in the pool, and releases any that point to dead sessions. A
`claim_events` table records the claim lifecycle for the admin event stream.

## Scopes

| Scope | Key role | Can do |
|---|---|---|
| Inference | `inference` | claim, release, mine, chat/completions |
| Admin | `admin` | All of the above + list all claims, force-release |

## Source files

`src/routes/claims.rs`, `src/routes/claims_admin.rs`, `src/session/claims.rs`,
`src/session/inflight.rs`, `src/routes/inference.rs`
