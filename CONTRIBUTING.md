# Contributing to Pistachio

Thanks for your interest. Pistachio is a Rust client for Morpheus decentralized
inference, with a React/TypeScript web UI embedded into the binary.

## Prerequisites

- Rust stable (1.75+), via [rustup](https://rustup.rs)
- Node.js 22+ and npm (for the UI)

## Build, test, lint

```bash
# Build the binary
cargo build --release

# Build the embedded UI (required before `serve`)
cd ui && npm install && npm run build && cd ..

# Tests
cargo test

# Lint / format
cargo clippy
cargo fmt
```

`cargo check` must stay green. The UI is type-checked with `tsc` and built with Vite.

## Cargo feature flags

The crate is feature-gated so it can build lean (CLI only) or full (server + UI):

| Feature | Enables | Notes |
|---------|---------|-------|
| `cli` | CLI parsing (`clap`, `toml`) + pulls in `serve` | default |
| `server` | Core HTTP server (`axum`, `tower`) | pulled in by `serve` |
| `serve` | HTTP server, SSR, embedded UI, SQLite stores, tracing | default |
| `provenance` | Ed25519 signed inference receipts | **off by default**; pulls the separately-licensed `drm3-provenance` crate (see [README → Provenance](README.md#provenance)) |

The default build compiles with **no provenance source present**; signing is a no-op
unless you opt in with `--features provenance`.

```bash
cargo check                       # default
cargo check --features provenance # signed-receipt build
```

## Code layout

| Path | What |
|------|------|
| `src/` | Rust client source |
| `src/contracts/` | Direct Base smart-contract calls (sessions, bids, MOR token) |
| `src/session/`, `src/plan/` | Session lifecycle + automated staking |
| `src/morrpc/` | MOR RPC protocol — direct TCP to providers |
| `src/inference/`, `src/provider/` | Inference path and provider communication |
| `src/routes/`, `src/serve/`, `src/ssr.rs` | HTTP server, routing, server-side rendering (`serve` feature) |
| `src/anthropic.rs` | Anthropic ↔ OpenAI translation (Claude Code support) |
| `crates/base-rpc/` | Vendored resilient Base-RPC failover pool |
| `ui/` | React + Vite + TypeScript dashboard (built into the binary via `rust-embed`) |
| `model-catalog/` | Model registry (JSON) |
| `docs/` | Architecture, protocol, getting-started |

## Conventions

- Keep modules focused and small; prefer splitting a file over letting it sprawl.
- Run `cargo fmt` and `cargo clippy` before opening a PR.
- Commit messages describe **what changed and what you tested**, in imperative mood.
- Small, atomic commits over large mixed ones.
- Don't introduce a proxy/router dependency or Go code — Pistachio talks directly to
  contracts and providers.

## Pull requests

1. Fork, branch from `main`.
2. Make the change; keep `cargo check`, `cargo test`, and `cargo clippy` clean.
3. Update docs if behavior changed.
4. Open a PR describing the change, the rationale, and how you verified it.

## License

By contributing you agree your contributions are licensed under the repository's
[MIT License](LICENSE).
