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
# Build the dashboard before the binary so it can embed the assets.
(cd ui && npm ci && npm run build)
cargo build --release --locked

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

- The dashboard starts in setup mode without a wallet. Configure a Base wallet and RPC for live inference.
- The wallet must hold **MOR** (staked to open sessions, returned on close) and a little
  **ETH on Base** (gas). There is **no NFT, no pass, no account, no signup**.
- RPC defaults to free public Base endpoints; override with `BASE_RPC_URLS`.

## Cargo features

`default = ["cli", "server"]`; `cli` pulls in `serve`.

## Layout

| Path | What |
|------|------|
| `src/contracts/` | Direct Base contract calls (sessions, bids, MOR token) |
| `src/session/`, `src/plan/` | Session lifecycle + automated staking |
| `src/morrpc/`, `src/provider/`, `src/inference/` | Provider protocol + inference path |
| `src/routes/`, `src/serve/`, `src/ssr.rs` | HTTP server (`serve` feature) |
| `drm3-rpc-pool` (crate, `Cargo.toml`) | Resilient RPC failover pool, pulled from crates.io (the public DRM3Labs-OSS/drm3-rpc-pool repo) |
| `ui/` | React + Vite dashboard (embedded via `rust-embed`) |

## Conventions / gotchas

- Keep `cargo check`, `cargo clippy`, and the UI `tsc` green; run `cargo fmt`.
- Prefer small, focused modules.
- Don't add a proxy/router dependency or Go code - Pistachio talks directly to chain + providers.
- Build the UI before `serve`.
- A new session has a ~30s on-chain sync cooldown before it's usable for inference.
- **CRITICAL ON-CHAIN STAKING GOTCHA (~24h MOR Hold on Base Diamond):**
  - On Base mainnet's Morpheus Diamond `SessionRouter` (`0x6aBE1d282f72B474E54527D93b979A4f64d3030a`), **closing ANY session — even after natural expiry AND with a valid provider-signed `session.report` (non-dispute close) — routes the returned collateral into the protocol's ~24-hour `getUserStakesOnHold` (`LOCKED`) bucket** before `withdrawUserStakes` releases it back to liquid `WALLET`.
  - **NEVER early-close ("pull back") active sessions** — let them expire naturally so Auto-Reclaim settles them cleanly with a provider-signed report (avoiding dispute/slashing penalties) and Auto-Withdraw sweeps them back to wallet once unlocked.
  - **NEVER churn rapid 5–10m test sessions on a small wallet** unless explicitly requested — every closed session locks its MOR for 24h. For testing concurrency, open minimum-stake lanes on low-rate providers (`0.14–0.50 MOR/day`) or size real production lanes for multi-hour utility (`4h–24h`).
- **PRIVATE KEY CUSTODY:**
  - Never generate, fund, or operate a live wallet whose private key exists only in an ephemeral host or cloud secret store. Always verify the key derives the expected address and store an encrypted offline/biometric backup before funding it.
- **TypeScript & Formatting:**
  - Write all Node/UI scripts and examples in strict TypeScript (`.ts`, not `.mjs`), formatted cleanly with concise comments.

## More

[README](README.md) · [Getting Started](docs/runbooks/getting-started.md) ·
[Known Issues & Gotchas](docs/security/gotchas.md) · [Contributing](CONTRIBUTING.md) ·
[Architecture](docs/architecture/README.md)
