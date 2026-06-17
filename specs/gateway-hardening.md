# Gateway Architecture — As Built

> Architecture of the Pistachio inference gateway: admin/inference plane separation, access control, and OpenAI compatibility.

**Status:** As-Built (originally spec'd 2026-03-15, implemented 2026-03-20+)
**Author:** Rob + Claude

---

## Context

Pistachio is a complete inference engine — session management, staking, provider communication, load balancing, UI. It replaces the Lumerin node with a light, modular Rust binary. One process, one port, direct to Morpheus smart contracts.

This document describes the gateway hardening that was implemented for hosted deployment at pistachio.inference.drm3.network.

---

## Architecture: Two Planes

### Inference Plane

The public-facing API. OpenAI-compatible. Used by developers and applications consuming AI inference.

| Method | Path | Purpose |
|--------|------|---------|
| `POST` | `/inference/v1/chat/completions` | Chat inference (OpenAI-compatible) |
| `GET` | `/inference/v1/models` | Available models |
| `GET` | `/inference/health` | Service health |
| `GET` | `/inference/api/auth/me` | Current identity |

**Access:** Any authenticated user (inference or admin role).

**Contract:**
- Requests and responses match the OpenAI Chat Completions API exactly
- Error responses match OpenAI format: `{ "error": { "message", "type", "param", "code" } }`
- Extra metadata returned in `morpheus_meta` field (OpenAI clients ignore unknown fields)
- Streaming supported via SSE (`stream: true`)

### Admin Plane

Internal management API. Used by operators to manage staking, sessions, wallet, and load balancer configuration.

| Method | Path | Purpose |
|--------|------|---------|
| `GET` | `/admin/api/sessions` | List staked sessions |
| `POST` | `/admin/api/sessions` | Create session (stake MOR) |
| `DELETE` | `/admin/api/sessions/:id` | Close session |
| `GET` | `/admin/api/sessions/expired` | Expired sessions |
| `POST` | `/admin/api/sessions/close-expired` | Reclaim expired stakes |
| `GET` | `/admin/api/wallet` | Wallet balances |
| `GET` | `/admin/api/wallet/stakes-on-hold` | Pending stake releases |
| `POST` | `/admin/api/wallet/withdraw-stakes` | Withdraw pending stakes |
| `GET` | `/admin/api/pricing` | Model pricing |
| `GET` | `/admin/api/marketplace` | Cached marketplace data |
| `POST` | `/admin/api/marketplace/refresh` | Force cache refresh |
| `GET` | `/admin/api/plan` | Current stake plan |
| `POST` | `/admin/api/plan` | Set/update stake plan |
| `POST` | `/admin/api/plan/start` | Start auto-stake plan |
| `POST` | `/admin/api/plan/stop` | Stop auto-stake plan |
| `GET` | `/admin/api/plan/templates` | Plan templates |
| `GET` | `/admin/api/plan/log` | Plan execution log |
| `GET` | `/admin/api/logs` | Recent structured logs |
| `WS` | `/admin/ws/logs` | Real-time log stream |
| `GET` | `/admin/api/cache/status` | Cache service status |

**Edge gateway enforcement:** Block `/admin/*` at the Cloudflare Access level for inference-only deploys. No SDK code changes needed.

**Access:** Admin role only.

### UI

Single UI with role-based view switcher in the navigation menu:

- **Admin view:** Full dashboard — sessions, wallet, plans, marketplace, logs (current UI)
- **Inference view:** Simplified — chat playground, model browser, usage stats

The UI detects the user's role from the auth context and shows the appropriate default view. Admins can switch between views. Inference users only see the inference view.

---

## Access Control

### Design Principle

**Auth happens at the edge, not in Rust.** The SDK trusts identity headers from Cloudflare Access and falls back to API keys for programmatic/local access. No password hashing, no session tokens, no JWT libraries in the Rust codebase.

### Authentication Flow

```
Request arrives
  │
  ├─ Cf-Access-Authenticated-User-Email header present?
  │   → Cloudflare Access mode (browser users via Google SSO)
  │   → Extract email, resolve role from config
  │
  ├─ Authorization: Bearer <api_key> header present?
  │   → API key mode (programmatic access, local dev, CI/CD)
  │   → Look up key, resolve role + identity from config
  │
  └─ Neither?
      → 401 Unauthorized
```

### Role Resolution

Simple config-driven mapping. No database, no user management.

```toml
[access]
# Admins - full access to both planes
admins = [
  "support@drm3.io",
  "rob@7sigma.io",
  "robertjchristian@gmail.com",
]

# API keys - for programmatic access
[access.keys]
# Admin key
drm3_sk_admin_abc123 = { role = "admin", name = "Rob CLI" }
# Inference-only key
drm3_sk_inf_xyz789 = { role = "inference", name = "Demo App" }

# Everyone else who authenticates via Cloudflare Access = inference role
```

### Why Google SSO

All three admin emails are Google accounts (@drm3.io via Google Workspace, @7sigma.io via Google Workspace, @gmail.com native). One auth provider covers everything.

### Cloudflare Access Setup (Operator)

1. Cloudflare dashboard: Zero Trust > Access > Applications
2. Add application: Self-hosted, `pistachio.inference.drm3.network`
3. Auth method: Google SSO
4. Policy: Allow any Google-authenticated user
5. SDK handles admin vs inference role mapping internally

### Deployment Modes

| Mode | Auth | Use Case |
|------|------|----------|
| Local dev | API key via CLI flag | `pistachio serve --api-key drm3_sk_dev` |
| Behind Cloudflare | Cloudflare headers + API key fallback | Production/demo |
| Open (current) | No auth | Backwards-compatible, localhost only |

---

## OpenAI Compatibility

### Goal

Any OpenAI SDK client works by changing only the base URL and API key:

```python
from openai import OpenAI

client = OpenAI(
    base_url="https://pistachio.inference.drm3.network/v1",
    api_key="drm3_sk_inf_xyz789"
)

response = client.chat.completions.create(
    model="llama-3.3-70b",
    messages=[{"role": "user", "content": "Hello"}]
)
```

No custom SDK needed. Standard OpenAI tooling works out of the box.

### Error Response Format (Change Required)

**Current:**
```json
{"error": "No open lane for model"}
```

**Required:**
```json
{
  "error": {
    "message": "No open lane for model llama-3.3-70b. Stake MOR to open a session.",
    "type": "invalid_request_error",
    "param": "model",
    "code": "no_open_lane"
  }
}
```

**HTTP status code mapping:**

| SDK Error | HTTP Status | OpenAI Type |
|-----------|-------------|-------------|
| No open lane | 404 | `invalid_request_error` |
| Model not found | 404 | `invalid_request_error` |
| Provider timeout | 504 | `server_error` |
| Provider error | 502 | `server_error` |
| Rate limited | 429 | `rate_limit_error` |
| Invalid request | 400 | `invalid_request_error` |
| Unauthorized | 401 | `authentication_error` |
| Forbidden (wrong role) | 403 | `permission_error` |

### Morpheus Metadata

Extra fields in the chat completion response (ignored by OpenAI clients):

```json
{
  "id": "chatcmpl-...",
  "object": "chat.completion",
  "choices": [...],
  "usage": {...},
  "morpheus_meta": {
    "session_id": "0x...",
    "provider": "0x...",
    "model_id": "0x...",
    "stake": "10000000000000000000",
    "cost_mor_per_second": "0.000063",
    "latency_ms": 1234
  }
}
```

---

## Audit Logging

Every authenticated request is logged with identity context:

```
[2026-03-15 12:34:56] [inference] support@drm3.io POST /v1/chat/completions model=llama-3.3-70b tokens=342 latency=1.2s
[2026-03-15 12:35:01] [admin] rob@7sigma.io GET /admin/sessions
[2026-03-15 12:35:10] [inference] drm3_sk_inf_xyz789 POST /v1/chat/completions model=qwen3-32b tokens=128 latency=0.8s
```

**Fields:**
- Timestamp
- Role (admin/inference)
- Identity (email or API key name)
- Method + path
- Model (for inference requests)
- Token count
- Latency
- Error code (if failed)

Accessible via `/admin/logs` and `/admin/ws/logs` (existing WebSocket stream, extended with identity).

---

## Security Considerations

### Threat Model

The gateway exposes session management (staking) and inference. With access control in place:

| Attack | Mitigation | Residual Risk |
|--------|-----------|---------------|
| Unauthorized access | Cloudflare Access + API keys | Low — edge auth |
| Malicious restaking | Admin role required for staking ops | Low — config-driven admin list |
| Inference abuse | Audit logging, rate limits possible | Medium — bounded by MOR stake |
| Wallet drain | SDK doesn't expose transfer/send | None — not possible via API |
| Accidental port exposure | Non-standard port (19377+ range) | Low — nothing else runs there |
| Wrong service on tunnel | Tunnel bound to specific machine credentials | Low — machine-specific |

### Worst Case (Authenticated Attacker)

An authenticated inference user could:
- Send many inference requests (bounded by available lanes/sessions)
- That's it — no access to admin endpoints

An authenticated admin attacker could:
- Restake or cancel sessions (max damage: ~500 MOR locked for 1 day)
- Change the auto-balancer plan
- Cannot transfer tokens or drain wallet

### Port Convention

Reserve port range `19377-19399` for Cloudflare-tunneled services on dev machines. Nothing else should bind to this range.

| Port | Service |
|------|---------|
| 19377 | Inference gateway |
| 19378-19399 | Reserved for future tunneled services |

---

## Implementation Status

| Phase | Goal | Status |
|-------|------|--------|
| 1. OpenAI Error Compatibility | Any OpenAI client works | **DONE** — `/v1/chat/completions` works with OpenAI Python/Node SDKs |
| 2. Route Separation | Admin/inference boundary | **DONE** — `/admin/*` for management, `/v1/*` for inference |
| 3. Access Control | Role-based auth in Rust | **DONE** — `pistachio gateway` sets `GATEWAY_REQUIRE_AUTH=true`, Bearer token auth via keystore |
| 4. UI Role Switcher | Role-appropriate views | **NOT STARTED** — single admin view only |
| 5. Gateway Mode | CLI mode for deployment | **DONE** — `pistachio gateway` command, deployed on Fly.io |
| 6. Integration Testing | E2E proof | **PARTIAL** — tested manually, no automated harness |

### What's Built

- **Route separation**: Admin endpoints under `/admin/api/*`, inference at `/v1/*`
- **Gateway mode**: `pistachio gateway` auto-enables auth, deployed at pistachio.inference.drm3.network
- **API key management**: SQLite keystore at `~/.pistachio/keys.db` (`src/keystore.rs`), CRUD via `/admin/api/keys`, auto-generates default key on first run
- **API docs page**: Live key/model selectors, all code examples inject selected key + model
- **OpenAI compatibility**: Works with standard OpenAI Python/Node SDKs by changing base_url
- **Anthropic compatibility**: `/v1/messages` endpoint for Claude Code

### What's NOT Built

- UI role switcher (admin vs inference views)
- Cloudflare Access SSO integration (currently API keys only, no Google SSO)
- Per-key rate limits and model restrictions (keystore has roles but no rate limiting)
- Usage tracking per key (last_used_at updated, but no token counting)
- Automated integration test harness

---

## Future Considerations

### Cloudflare Tunnel

Expose the gateway at `pistachio.inference.drm3.network` via Cloudflare Tunnel. Named tunnel with machine-specific credentials, Cloudflare Access with Google SSO, DNS via `cloudflared tunnel route dns`. Independent of the implementation phases above — can be set up once the gateway runs locally.

### Provenance Integration

Attach cryptographic receipts (via `drm3-provenance`) to every inference request: model, provider, stake, timestamp — all signed with Ed25519. Return receipt in `morpheus_meta.receipt`. Chain receipts for Synapse pipeline operations. Merkle root anchoring for batch verification. Depends on key management decisions (which keypair signs?) and public key discovery (where do verifiers find keys?).

### Multi-Wallet Support

Current: one wallet per deployment (private key in `.env`). For scaling: one instance per wallet with separate ports and tunnel hostnames. Multi-wallet in a single instance adds significant complexity and isn't warranted until operating more than 5 wallets.

---

## Decisions Log

| Date | Decision | Rationale |
|------|----------|-----------|
| 2026-03-15 | Auth at Cloudflare edge, not in Rust | SDK stays simple; Cloudflare handles login, MFA, SSO |
| 2026-03-15 | Google SSO for browser auth | All admin emails are Google accounts |
| 2026-03-15 | API keys for programmatic access | CI/CD, scripts, OpenAI client integrations |
| 2026-03-15 | Admin list in config, everyone else = inference | Simple RBAC without user management |
| 2026-03-15 | Port 19377+ range for tunneled services | Prevents accidental exposure of other services |
| 2026-03-15 | Standard OpenAI client, no custom SDK | Zero adoption friction |
| 2026-03-15 | Provenance deferred | Requires key management decisions; gateway value stands alone |
| 2026-03-15 | Single wallet per deployment | Sufficient for current scale |
