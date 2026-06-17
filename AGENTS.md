# AGENTS.md - Pistachio

Guidance for AI coding agents (and humans) working in this repo. Everything here is
**as-built** and verified against the code.

## What this is

Pistachio is a Rust client for **Morpheus** decentralized AI inference. One binary
that talks **directly** to the Morpheus smart contracts on Base (via JSON-RPC) and to
inference providers (via TCP, the MOR RPC protocol). No proxy, no router service. It
ships a React/TypeScript dashboard embedded into the binary.

## Build, run, test

```bash
# Build the binary
cargo build --release

# Build the embedded web UI (REQUIRED before `serve`, or the dashboard is blank)
cd ui && npm install && npm run build && cd ..

# Run
./target/release/pistachio serve          # HTTP server + dashboard on :19377
./target/release/pistachio chat "hi" --model llama-3.3-70b
./target/release/pistachio doctor          # readiness check

# Test / lint / format
cargo test
cargo clippy
cargo fmt
cd ui && npx tsc -p . --noEmit             # UI type-check
```

`cargo check` and the UI `tsc`/build must stay green.

## To actually run it (runtime requirements)

- `PISTACHIO_PRIVATE_KEY=0x...` - a Base wallet key (required).
- The wallet must hold **MOR** (staked to open sessions, returned on close) and a little
  **ETH on Base** (gas). There is **no NFT, no pass, no account, no signup**.
- RPC defaults to free public Base endpoints; override with `MORPHEUS_RPC_URL`.

## Cargo features

`default = ["cli", "server"]`; `cli` pulls in `serve`. The `provenance` feature is
**off by default** and pulls the separately-licensed proprietary `drm3-provenance`
crate (see README → Provenance). The default build compiles with **no provenance
source present**; signing is a no-op.

## Layout

| Path | What |
|------|------|
| `src/contracts/` | Direct Base contract calls (sessions, bids, MOR token) |
| `src/session/`, `src/plan/` | Session lifecycle + automated staking |
| `src/morrpc/`, `src/provider/`, `src/inference/` | Provider protocol + inference path |
| `src/routes/`, `src/serve/`, `src/ssr.rs` | HTTP server (`serve` feature) |
| `crates/base-rpc/` | Vendored resilient Base-RPC failover pool |
| `ui/` | React + Vite dashboard (embedded via `rust-embed`) |

## Conventions / gotchas

- Keep `cargo check`, `cargo clippy`, and the UI `tsc` green; run `cargo fmt`.
- Prefer small, focused modules.
- Don't add a proxy/router dependency or Go code - Pistachio talks directly to chain + providers.
- Build the UI before `serve`.
- A new session has a ~30s on-chain sync cooldown before it's usable for inference.

## More

[README](README.md) · [Getting Started](docs/GETTING_STARTED.md) ·
[Contributing](CONTRIBUTING.md) · [Architecture](docs/architecture/README.md)
