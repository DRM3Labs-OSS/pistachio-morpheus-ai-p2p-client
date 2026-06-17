---
name: get-started
description: Onboard a developer to Pistachio - verify the toolchain, build the binary and UI, configure wallet + RPC, run it, and confirm a working inference request. Walks through each step and troubleshoots. Use when someone wants to set up, build, run, or get started with this repo.
---

# Get Started with Pistachio

You are onboarding a developer to this repo. Be slick: do the mechanical checks
yourself, report each step's status crisply, fix common problems as you go, and ask
the human only for what only they can provide (a funded wallet key). Don't dump logs.

## 1. Acquire context
Read `README.md`, `AGENTS.md`, and `docs/GETTING_STARTED.md`. Pistachio is a Rust
Morpheus inference client (CLI + server + embedded React UI) that talks directly to
the Morpheus contracts on Base (JSON-RPC) and to providers over MOR-RPC (TCP). No
proxy, no off-chain database.

## 2. Verify toolchain
- `cargo --version` - Rust stable 1.75+ (if missing, point to https://rustup.rs).
- `node --version` (22+) and `npm --version` - needed to build the UI.
Report what's present vs missing before continuing.

## 3. Build
- `cargo build --release`
- `cd ui && npm install && npm run build && cd ..` - REQUIRED, or the dashboard is blank.
Confirm both succeed. If `cargo check` errors, surface the first error and fix it.

## 4. Configure (ask the human)
- Base wallet key: `export PISTACHIO_PRIVATE_KEY=0x...` - only the human can supply this.
- RPC defaults to free public Base endpoints; offer `MORPHEUS_RPC_URL` to override.
- Remind them the wallet needs **MOR** (locked to open sessions, returned on close)
  plus a little **ETH on Base** for gas. There is no NFT, pass, account, or signup.

## 5. Check readiness, then run
- `./target/release/pistachio doctor` - walk through any failures (wallet, RPC, ETH,
  MOR, providers) and fix them with the human.
- First inference: `./target/release/pistachio chat "hello" --model llama-3.3-70b`
- Or the server: `./target/release/pistachio serve` → dashboard + API on :19377.
- For Claude Code: `export ANTHROPIC_BASE_URL=http://localhost:19377/inference`.

## 6. Confirm success
Confirm a real model response came back (or the dashboard loaded with live data).
Summarize what's running and the few commands they'll use next.

## Troubleshooting
- Blank dashboard → UI not built (`cd ui && npm run build`).
- `doctor` shows MOR/ETH = 0 → fund the wallet on Base.
- HTTP 429 from RPC → free-RPC rate limit; it auto-rotates, or set `MORPHEUS_RPC_URL`.
- "No active session" right after staking → ~30s on-chain sync cooldown; wait and retry.
- Inference times out → provider may be down; it retries across providers, check `doctor`.

## Optional: provenance
Signed inference receipts live behind the off-by-default `provenance` cargo feature
(it pulls the separately-licensed `drm3-provenance` crate). Mention only if asked;
the default build runs fine without it.
