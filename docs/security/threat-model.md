# Threat Model & Hardening

## The wallet key controls everything

Your private key controls both funds and identity:

- **On-chain (financial):** stakes/unstakes MOR, opens/closes sessions, withdraws
  held stakes.
- **Provider protocol:** signs the MOR-RPC session handshake with each provider.

A compromised key grants all of it: it can move your MOR, open and close
sessions, and impersonate you to providers. Treat it as a hot wallet key.

**Server pattern:** use a dedicated low-balance hot wallet that holds only the
MOR you intend to stake plus a little ETH for gas. Never put a main wallet key on
a server.

## Key storage

- The wallet key is stored in `~/.pistachio/config.toml`. Pistachio sets the file
  to owner-only permissions (`chmod 600`) on creation.
- Local SQLite stores live under `~/.pistachio/` (e.g. `pistachio.db`). Treat the
  directory as sensitive; do not commit any of it.
- Legacy installs may have `~/.mor/config.toml` - same handling.

## Trust boundaries

| Boundary | Posture |
|---|---|
| **Local mode** (`pistachio serve`) | Binds `localhost:19377`. No API key required - anyone with access to the machine can send inference requests. By design: local mode trusts the local user. |
| **Gateway mode** (`GATEWAY_REQUIRE_AUTH=true`) | Bearer tokens required on inference endpoints. Keys managed in a local SQLite keystore; key format is `pst_`-prefixed. `GATEWAY_REQUIRE_AUTH` alone installs the gate (v0.32.1); `GATEWAY_INSTANCE` is a display label and never changes whether the gate is on. With the gate on and no key configured, every request is rejected. |
| **A web page in your browser** | Any page you visit can send a form or `fetch` request to `localhost:19377`. Since v0.33.0 the doors that move the wallet refuse it (403): `POST /admin/api/setup/private-key` and `/setup/clear-wallet`; every write to `/admin/api/sessions*` and `POST /admin/api/operations/reclaim`; `POST /admin/api/wallet/withdraw-stakes`; every write to `/admin/api/plan*` and `POST /admin/api/templates/:id/activate`. Each needs the `X-Pistachio-CSRF` header, equal (constant-time compare) to a token of 32 random bytes made when the server starts and held only in memory. A browser `Origin` must be the dashboard's own (`http://localhost:<port>`, `http://127.0.0.1:<port>`, `http://[::1]:<port>`, the UI dev server `http://localhost:3031`, and in gateway mode the request's own host), and a `Sec-Fetch-Site` must be `same-origin` or `none`. In local mode the `Host` header never makes an origin trusted, so a DNS-rebinding page is refused. The dashboard reads the token from `GET /admin/api/csrf`, which makes the same origin check and sends no CORS header. A valid gateway key in `Authorization: Bearer` stands in for the token, since a browser never adds it on its own; a session cookie does not. The plan loop sends the token on its own calls. Other admin writes (keys, templates, RPC, database) have no token yet; JSON bodies and `DELETE` still need a CORS preflight, which answers the localhost allow-list only. |
| **Error mode** (wallet set, client failed to load) | Serves the set-key and clear-wallet doors. Since v0.33.0 it binds like normal mode: `127.0.0.1`, or `0.0.0.0` behind the auth gate when `GATEWAY_REQUIRE_AUTH` is on. Its CORS answers the localhost allow-list only. Earlier builds bound `0.0.0.0` with no gate and answered CORS for any origin. |
| **Provider TCP** | Each provider is an independent, anonymous TCP service. It sees your prompts and your wallet address (you signed the handshake). It can be slow, broken, or hostile - see [gotchas.md](gotchas.md). Its response is text to the dashboard: the chat's raw Request and Response tabs escape `&`, `<` and `>` before they highlight the JSON (v0.32.2), so markup in a completion is shown, never run on the dashboard origin. |
| **Base RPC** | Reads/writes go through public RPC endpoints by default. An RPC can censor or lie about reads; the failover pool mitigates outages but not a malicious endpoint. Use your own trusted RPC (`BASE_RPC_URLS`) for high-value operation. |

## Gateway key handling - current limitation

Gateway keys are currently stored in plaintext in local SQLite, and the admin API
can return full keys. Treat the keystore and the entire admin plane as sensitive,
and do not expose the admin plane publicly. See [gotchas.md](gotchas.md) for known
limitations and operational hardening notes.

## Hardening checklist

- Dedicated low-balance hot wallet only.
- Never expose the admin plane (`/admin/*`) to the public internet.
- Use a private RPC endpoint for production via `BASE_RPC_URLS`.
- Run a single instance per wallet (in-memory state; multiple instances
  split-brain).
- Add a minimum-balance guard if running the auto-staker unattended (see
  [gotchas.md](gotchas.md) - stake drift).
