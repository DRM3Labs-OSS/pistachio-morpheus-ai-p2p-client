<p align="center">
  <img src="assets/morpheus.png" alt="Pistachio" width="120" />
</p>

<h1 align="center">Pistachio</h1>

<p align="center">
  <strong>A Morpheus decentralized-inference client. CLI + server, direct to the chain and to providers. Your wallet, your keys, your compute.</strong>
</p>

<p align="center">
  <a href="https://github.com/DRM3Labs-OSS/pistachio/actions/workflows/ci.yml">
    <img src="https://github.com/DRM3Labs-OSS/pistachio/actions/workflows/ci.yml/badge.svg" alt="CI" />
  </a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License" /></a>
</p>

---

## What Pistachio is

Pistachio is a single Rust binary that talks to the [Morpheus](https://mor.org)
staked-inference network on Base mainnet. It is both:

- a **CLI** — open and close staking sessions, run inference, check wallet
  readiness, benchmark providers; and
- a **server** — an OpenAI- and Anthropic-compatible HTTP gateway (default port
  `19377`) with an embedded web UI.

There is no proxy, no router service, and no off-chain database. Pistachio reads
all state directly from Base-chain contracts via RPC, and talks to inference
providers directly over the MOR-RPC TCP protocol.

```mermaid
flowchart LR
    you([you]) --> pist["Pistachio<br/>(CLI / server)"]
    pist -->|RPC| chain["Base mainnet — Morpheus Diamond<br/>sessions · bids · models · balances"]
    pist -->|"MOR-RPC (TCP)"| prov["MOR providers<br/>(inference)"]
```

## How it works

- **The chain is the source of truth.** Providers, bids, model IDs, sessions,
  and balances all come from on-chain reads. No intermediate cache.
- **Sessions are concurrency lanes.** Lock MOR to open a session; one session is
  one concurrent inference lane. The SDK opens, refreshes, and reclaims sessions
  automatically.
- **Free RPCs out of the box.** A failover pool cycles through public Base RPCs
  (llamarpc, publicnode, drpc, …) and falls back to a user-provided endpoint
  (e.g. Alchemy) if configured. No paid account required.
- **Inference is OpenAI/Anthropic compatible.** Point any OpenAI or Anthropic
  client at the local server.

## Build

Requires a recent stable Rust toolchain and Node.js (for the UI).

```bash
# 1. Build the web UI (the server embeds ui/dist/)
cd ui && npm install && npm run build && cd ..

# 2. Build the binary
cargo build --release
```

The binary is `target/release/pistachio`.

> A plain `cargo build` works too — the UI is only needed if you want the web
> dashboard. Without `ui/dist/`, the server runs API-only.

## Run

**What you need to run it:** a wallet (private key) funded with **MOR** to stake
and **ETH on Base** to pay gas for session open/close transactions. That is all.

There is **no DRM3 account, no NFT or access pass, and no signup** in this build.
Identity is your wallet; access is your MOR balance and Base gas.

```bash
# Set your wallet key (hex, 0x-prefixed) — see .env.example
export PISTACHIO_PRIVATE_KEY=0x...

# Start the server (UI + API on http://localhost:19377)
./target/release/pistachio serve

# Or use the CLI directly
./target/release/pistachio doctor                 # readiness check
./target/release/pistachio chat "Hello" --model llama-3.3-70b
./target/release/pistachio benchmark --url http://localhost:19377
```

Copy `.env.example` to `.env` and fill in your values; the server loads it
automatically. Never commit a real key.

### Use with OpenAI / Anthropic clients

```bash
# OpenAI-compatible
curl http://localhost:19377/inference/v1/chat/completions \
  -d '{"model":"llama-3.3-70b","messages":[{"role":"user","content":"hi"}]}'

# Anthropic-compatible (e.g. Claude Code)
export ANTHROPIC_BASE_URL=http://localhost:19377/inference
```

## Cargo features

| Feature | Default | What it enables |
|---------|:-------:|-----------------|
| `cli` | yes | CLI argument parsing (`clap`) + `serve` |
| `server` | yes | Core HTTP server (`axum`, `tower`) |
| `serve` | yes | Full server: routes, SSR, embedded UI, SQLite stores |
| `provenance` | no | Optional Ed25519 provenance receipt signing (see below) |

See [Provenance](#provenance) below for the optional signing feature.

## What differs from the private build

This is the open-source edition of Pistachio. Compared with the internal DRM3
build, it has:

- **No DRM3 infrastructure coupling** — no explorer / scanner / status / support
  service calls, no snapshot CDN, no warrant or NFT-pass gating. Marketplace and
  session data are read straight from Base-chain contracts.
- **No DRM3-internal test tooling** — the network-canary and load-test UI and
  routes are removed. The generic `benchmark` command stays.
- **No app-level OFAC geofence** — that is DRM3 compliance policy, not a property
  of the Morpheus client.
- **Provenance is opt-in** — off by default; the private build ships it on.

The Morpheus core is intact: session open/close, bids, the MOR token, staking
and auto-restake, inference, the MOR-RPC TCP protocol, and on-chain transaction
signing.

## Provenance

Pistachio can optionally sign each inference response with a per-instance
Ed25519 key and attach a `_drm3_provenance` receipt, so a consumer can verify
the request/response pair came from this instance.

This is an **optional, off-by-default** cargo feature. With the feature off,
signing is a clean no-op and **no provenance source is required to build** — the
default build compiles without it.

```bash
cargo build --release --features provenance
```

Enabling it pulls in the separately-licensed proprietary
[`drm3-provenance`](https://github.com/drm3labs/drm3-provenance) crate as a git
dependency.

> **License carve-out:** `drm3-provenance` is a proprietary, separately-licensed
> crate. It is **NOT** covered by this repository's MIT license. Enabling the
> `provenance` feature subjects you to that crate's own license terms.

The call sites are feature-gated and degrade to no-ops when the feature is off
(see `src/provenance.rs` and `src/signer.rs`). The usage pattern:

```rust
// Off by default → this is a no-op and drm3-provenance is never linked.
// With --features provenance → signs and inserts "_drm3_provenance".
let mut response = serde_json::json!({ "choices": [/* ... */] });
crate::provenance::sign_json("inference.chat", &mut response);

// The per-instance public key (the provenance identity), or None when
// the feature is disabled or no signer is initialized:
let pubkey: Option<String> = crate::signer::public_key();
```

## License & attribution

MIT © DRM3 Labs Corp. See [`LICENSE`](LICENSE).

The "Powered by DRM3 Labs Corp." attribution, the Pistachio name, and the
`drm3-provenance` component name are kept as attribution (MIT does not require
this; the project ships them anyway). To repoint a fork at your own release
channel, see [`docs/FORKING.md`](docs/FORKING.md).

Created by [@robertjchristian](https://github.com/robertjchristian).
