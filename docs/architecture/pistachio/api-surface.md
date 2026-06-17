# Pistachio API Surface

Status: as-built for the current Rust server. Routes below are taken directly
from `src/serve/route_groups.rs` and `src/serve/route_groups_admin.rs`.

Pistachio has two API planes:

- `/inference/*` — user-facing inference and lightweight status.
- `/admin/*` — local management, staking, wallet, logs, diagnostics, plans, templates, keys.

The UI client may call short names such as `/api/sessions`; `ui/src/api/client/base.ts` prefixes them to the correct plane.

## Inference Plane

| Method | Path | Purpose |
|---|---|---|
| POST | `/inference/v1/chat/completions` | OpenAI-compatible chat completions. |
| POST | `/inference/v1/messages` | Anthropic-compatible messages. |
| GET | `/inference/v1/models` | OpenAI-compatible model list. |
| POST | `/inference/v1/sessions/claim` | Claim exclusive access to a session lane. |
| POST | `/inference/v1/sessions/release` | Release a claimed session. |
| GET | `/inference/v1/sessions/mine` | List caller's active claims. |
| GET | `/inference/health` | Basic health + lane stats. |
| GET | `/inference/ping` | Liveness ping. |
| GET | `/inference/api/sdk/status` | SDK/UI startup status. |
| GET | `/inference/api/startup` | Startup progress. |
| GET | `/inference/api/mor/price` | MOR/USD price. |
| GET | `/inference/api/auth/me` | Current auth identity. |
| GET | `/inference/api/models` | UI model catalog endpoint. |
| GET | `/llms.txt`, `/llms-full.txt` | Plaintext API reference for agents. |

## Admin Plane

| Method | Path | Purpose |
|---|---|---|
| GET | `/admin/api/sessions` | Active sessions grouped by model. |
| POST | `/admin/api/sessions` | Open a new staked session. |
| DELETE | `/admin/api/sessions/:session_id` | Close a single session. |
| GET | `/admin/api/sessions/expired` | Expired/claimable sessions. |
| POST | `/admin/api/sessions/close-expired` | Legacy blocking reclaim endpoint. |
| POST | `/admin/api/sessions/refresh` | Force a session refresh from chain. |
| POST | `/admin/api/sessions/batch` | Batch-create sessions (used by the plan manager). |
| POST | `/admin/api/setup/private-key` | Set the wallet private key during setup. |
| POST | `/admin/api/operations/reclaim` | Start background reclaim operation. |
| GET | `/admin/api/operations` | List running operations. |
| DELETE | `/admin/api/operations` | Cancel all running operations. |
| GET | `/admin/api/operations/:id` | Operation status/result. |
| GET | `/admin/api/reclaim/status` | Reclaim mode status. |
| POST | `/admin/api/reclaim/auto` | Enable automatic reclaim. |
| POST | `/admin/api/reclaim/manual` | Switch to manual reclaim. |
| GET | `/admin/api/wallet` | Wallet address and balances only. Session-derived totals do not live here. |
| GET | `/admin/api/wallet/stakes-on-hold` | On-hold stake buckets. |
| POST | `/admin/api/wallet/withdraw-stakes` | Withdraw available on-hold stakes. |
| GET | `/admin/api/models` | Models. |
| GET | `/admin/api/pricing` | Model pricing. |
| GET | `/admin/api/marketplace` | Marketplace view (direct from chain). |
| POST | `/admin/api/marketplace/refresh` | Refresh marketplace cache. |
| GET | `/admin/api/cache/status` | Chain cache status. |
| GET | `/admin/api/logs` | Recent logs. |
| GET | `/admin/api/logs/stream` | SSE log stream. |
| GET | `/admin/api/logs/trace/:trace_id` | Trace-filtered logs. |
| GET | `/admin/ws/logs` | WebSocket log stream. |
| GET | `/admin/api/diagnostic-report` | Markdown diagnostic report. |
| GET/POST | `/admin/api/plan` | Get or set staking plan. |
| POST | `/admin/api/plan/start` | Start plan loop. |
| POST | `/admin/api/plan/stop` | Stop plan loop. |
| GET | `/admin/api/plan/templates` | Plan templates. |
| GET | `/admin/api/plan/log` | Plan log. |
| GET/POST | `/admin/api/keys` | List/create gateway API keys. |
| DELETE/PATCH | `/admin/api/keys/:key_id` | Revoke/update gateway API key. |
| GET | `/admin/api/keys/:key_id/usage` | Key usage. |
| GET/POST | `/admin/api/groups` | API key groups. |
| GET/POST/PUT/DELETE | `/admin/api/templates...` | Staking templates (`:id`, `:id/activate`, `reset`). |
| GET/PUT | `/admin/api/preferences` | UI/template preferences. |
| GET/PUT | `/admin/api/rpc` | Base RPC pool config. |
| POST | `/admin/api/rpc/test` | Test RPC endpoint. |
| GET | `/admin/api/rpc/health` | RPC pool health. |
| GET | `/admin/api/rpc/log` | RPC call log. |
| GET | `/admin/catalog/export` | Export catalog. |
| GET | `/admin/api/telemetry` | Telemetry events (paginated, filterable). |
| GET | `/admin/api/telemetry/summary` | Telemetry summary (total events, success rate, avg latency). |
| DELETE | `/admin/api/telemetry` | Clear all telemetry data. |
| GET/POST | `/admin/api/model-health` | Model health probe records. |
| GET | `/admin/api/model-health/:model` | Health record for one model. |
| GET | `/admin/api/model-health/stats` | Aggregate health stats. |
| GET | `/admin/api/model-health/histogram` | Health histogram. |
| GET | `/admin/api/model-health/timeseries/:model` | Per-model health time series. |
| POST | `/admin/api/model-health/compact` | Compact health store. |
| POST | `/admin/api/model-health/flush` | Flush health store. |
| DELETE | `/admin/api/model-health/runs/:run_id` | Delete a stored health run. |
| GET | `/admin/api/claims` | Active session claims. |
| GET | `/admin/api/claims/events` | Claim event stream. |
| DELETE | `/admin/api/claims/:claim_id` | Release a claim. |
| GET | `/admin/api/tcp/log` | MOR-RPC TCP call log. |
| GET | `/admin/api/tcp/stats` | TCP transport stats. |
| GET | `/admin/api/tcp/session/:session_id` | TCP log for one session. |
| GET/DELETE | `/admin/api/database` | Database info / purge. |
| GET | `/admin/api/database/stats` | Database stats. |
| GET | `/admin/api/database/export` | Export database. |
| GET | `/admin/api/database/tables/:name` | Read a database table. |
| POST | `/admin/api/database/rebuild-session-cache` | Rebuild the session cache. |
| GET | `/admin/api/alerts` | Active alerts. |
| GET | `/admin/api/auth/me` | Current auth identity. |
| GET | `/admin/api/usage` | Usage summary. |
| POST | `/admin/api/nonce/reset` | Reset signing client (re-read nonce from chain). |
| GET | `/admin/api/update/context` | Update context. |
| POST | `/admin/api/update/install` | Install update when supported. |

## CLI Commands

| Command | Purpose |
|---|---|
| `pistachio serve` | Start HTTP server + UI on port 19377 |
| `pistachio gateway` | Start API-only gateway (auth required) |
| `pistachio doctor` | Readiness check — wallet, RPC, ETH, MOR, sessions, providers |
| `pistachio chat "prompt"` | Send a chat completion from CLI |
| `pistachio benchmark` | Benchmark inference throughput against a gateway |
| `pistachio lanes` | Show lane statistics |
| `pistachio wallet balance` | Show wallet ETH/MOR balances |
| `pistachio wallet approve` | Approve MOR spending for staking |
| `pistachio session list` | List active sessions |
| `pistachio session open <model>` | Stake a new session |
| `pistachio catalog list` | List available models |
| `pistachio config set <key>` | Set config (private-key, rpc-url, etc.) |
| `pistachio info` | Show version and config |
| `pistachio keys create <name>` | Create API key (gateway mode) |
| `pistachio groups` | Manage API key groups |
| `pistachio uninstall` | Remove binary and config |

All commands support `--output json` for programmatic use.

## Reduced Modes

Setup/error mode exposes only setup and status routes. Unregistered `/admin/api/*` and `/inference/api/*` paths must return JSON 503, not the SPA shell. This prevents the UI from trying to parse HTML as JSON.
