# Base RPC Configuration

Pistachio reads and writes on-chain state on **Base mainnet**. It does that via a pool of JSON-RPC providers that it tries in priority order, failing over on errors or rate limits.

## These are Base RPCs, not Morpheus RPCs

Morpheus runs on Base. The RPC endpoints configured here (llamarpc, publicnode, drpc, Base public RPC, Alchemy, Infura, QuickNode, Ankr, …) are generic Base mainnet providers. They are not Morpheus-specific. If you see older code or docs referring to `MORPHEUS_RPC_URL`, treat that variable name as a legacy alias. The canonical variable is `BASE_RPC_URLS`.

The "MOR RPC Protocol" is a completely different thing — it is direct TCP to inference providers and has nothing to do with JSON-RPC. Do not confuse the two.

## Why chaining matters

A single free provider will rate-limit you during any non-trivial workload. The pool solves this two ways:

1. **Failover.** If a provider returns 429, a timeout, or a 5xx, the pool demotes it and tries the next one. One success resets the failure counter.
2. **Rate-limit avoidance.** Spreading calls across multiple providers means none of them sees your full traffic. Free providers become more usable in aggregate than any one of them alone.

For gateway-mode operation (hosted multi-user demo), we recommend adding at least one paid provider with your own quota. See [Adding paid keys](#adding-paid-keys).

Pistachio **does not** gate gateway-mode operation on the presence of a paid RPC key. If six chained free providers cannot cope with your traffic, a single paid key would not save you either. Do not hesitate to run the gateway on free RPCs during evaluation.

## How to configure

Three sources, in order of precedence (highest first):

| Source | Where | When to use |
|---|---|---|
| **Settings UI (SQLite)** | `/admin/settings` — persisted in `~/.pistachio/pistachio.db` | Interactive setup, per-host customization |
| **`BASE_RPC_URLS` env var** | Shell / systemd unit / `.env` | Ops deployments, Docker, Fly.io |
| **Defaults** | Hardcoded — see below | Zero-config startup |

The UI, the env var, and the defaults are mutually-exclusive snapshots. The UI wins whenever it has saved rows. Clearing the UI list falls back to the env var; unsetting the env var falls back to defaults.

### Settings UI

Open `http://localhost:19377/admin/settings`. You can:

- Reorder endpoints (drag priority up or down).
- Add new endpoints with an optional label, capability whitelist, and client-side `max_rps` hint.
- Delete endpoints.
- Test an endpoint with one click — Pistachio sends `eth_blockNumber` + `eth_chainId` and shows the latency and chain id. Use this to verify your paid key before committing it.

Changes persist in SQLite and survive restarts.

### `BASE_RPC_URLS`

Comma-separated list, priority-ordered. Whitespace is trimmed.

```bash
export BASE_RPC_URLS="https://base-mainnet.g.alchemy.com/v2/YOUR_KEY,https://base-mainnet.infura.io/v3/YOUR_KEY,https://base.llamarpc.com"
pistachio serve
```

If you also set `MORPHEUS_RPC_URL` or `PISTACHIO_RPC_URL`, Pistachio logs a deprecation warning and uses them as a single-URL fallback.

### Default list (zero-config)

When no UI list and no env var are present, Pistachio uses four unauthenticated free endpoints:

- `https://base.llamarpc.com`
- `https://base-rpc.publicnode.com`
- `https://base.drpc.org`
- `https://mainnet.base.org`

These work out of the box for local development and evaluation.

## Free providers

Many Base providers offer a free tier. Rate limits and allowances change without notice, so **check each provider's current docs before committing to a tier**. The table below is a starting-point reference only.

| Provider | Docs | Free tier |
|---|---|---|
| Base public RPC (`mainnet.base.org`) | https://docs.base.org/tools/node-providers | Public; varies — check provider docs |
| dRPC (`base.drpc.org`) | https://drpc.org | Public; varies — check provider docs |
| LlamaRPC (`base.llamarpc.com`) | https://llamarpc.com | Public; varies — check provider docs |
| Publicnode (`base-rpc.publicnode.com`) | https://publicnode.com/ | Public; varies — check provider docs |
| 1rpc (`1rpc.io/base`) | https://docs.1rpc.io/ | Public; varies — check provider docs |
| Ankr (`rpc.ankr.com/base`) | https://www.ankr.com/docs/rpc-service/ | Free with signup; varies — check provider docs |
| Tenderly gateway (`base.gateway.tenderly.co`) | https://docs.tenderly.co | Free with signup; varies — check provider docs |
| MeowRPC (`base.meowrpc.com`) | https://meowrpc.com | Public; varies — check provider docs |

Treat every "free" number as a moving target. If you depend on a specific rate during production, read the provider's terms and confirm their current limits.

## Adding paid keys

Any paid provider that exposes a Base mainnet HTTPS JSON-RPC endpoint works. Common choices:

- **Alchemy** — sign up at https://www.alchemy.com/, create an app, select "Base Mainnet", copy the URL. Free tier exists; paid plans give higher throughput and better SLAs.
- **Infura** — sign up at https://www.infura.io/, enable the Base network, copy the URL.
- **QuickNode** — sign up at https://www.quicknode.com/, create a Base endpoint, copy the HTTPS URL.

Paste the provider URL (with your key in the path or query string) into the Settings UI, click "Test", then save. Or set it in `BASE_RPC_URLS`:

```bash
export BASE_RPC_URLS="https://base-mainnet.g.alchemy.com/v2/YOUR_KEY,https://base.llamarpc.com"
```

Priority order matters. Put the paid provider first if you want it to absorb most traffic, or last if you want it held in reserve for when free providers rate-limit.

## Capability routing

Some free endpoints don't return complete event logs or rate-limit `eth_getLogs` aggressively. The pool supports per-endpoint capability whitelists so you can route those calls only to endpoints that handle them well.

In the Settings UI, the "Add endpoint" form includes checkboxes for common capabilities (`eth_call`, `eth_getLogs`, `eth_blockNumber`, `eth_chainId`, `eth_getBalance`, `eth_getTransactionReceipt`, `eth_sendRawTransaction`). If you tick any boxes, the endpoint will only be used for those methods. Leave all boxes unchecked to let the endpoint serve everything (this is the usual case).

If no endpoint in the list supports a given capability, calls to that method will fail with `no healthy endpoints support method <name>`. The fix is to add an endpoint that does, or clear the capability whitelist on an existing one.

## Troubleshooting rate-limit errors

If Pistachio logs `rpc transport error` with status 429, or `all RPC endpoints failed`:

1. Check the Settings UI → Test each endpoint.
2. Add more endpoints (free or paid).
3. Put paid endpoints higher in priority so they absorb bursts.
4. If you are running the gateway for a demo with heavy traffic, add at least one paid provider with your own quota. Chained free providers tend to stop cooperating during real load.

Pistachio does not block operation on free-only configurations. If free providers are collectively failing, a single paid endpoint usually resolves it; if not, the workload is probably above what any single key can serve and you will want to shard across multiple paid providers.

## Implementation

The pool lives in the `drm3-base-rpc` crate, vendored into this repo at
`crates/base-rpc/` and consumed via a Cargo path dependency. See `src/rpc/` for
the Pistachio-side bridge and `src/rpc_store/` for the SQLite persistence layer.
The HTTP routes are in `src/routes/rpc.rs` (GET/PUT `/admin/api/rpc`, POST
`/admin/api/rpc/test`).
