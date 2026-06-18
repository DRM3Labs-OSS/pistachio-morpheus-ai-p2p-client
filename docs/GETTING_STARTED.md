# Getting Started

Pistachio is a Morpheus decentralized-inference client. It talks **directly** to the
Morpheus smart contracts on Base and to inference providers over TCP - no proxy, no
middleman service. This guide takes you from a clean clone to your first AI response.

## What you need

- **Rust** (stable, 1.75+) - <https://rustup.rs>
- **Node.js** 22+ and **npm** - to build the web UI
- A **Base wallet** (private key) funded with:
  - **MOR** - staked to open inference sessions (returned in full when the session closes)
  - **ETH on Base** - a small amount for transaction gas

> There is **no account, no signup, and no NFT/pass**. Your wallet *is* your identity.
> Your staking capacity is simply your wallet's MOR balance.

## 1. Clone and build

```bash
git clone https://github.com/DRM3Labs-OSS/pistachio
cd pistachio

# Build the binary
cargo build --release

# Build the web UI (required for `serve` - without it the dashboard is blank)
cd ui && npm install && npm run build && cd ..
```

The binary is now at `./target/release/pistachio`.

> **Put `pistachio` on your PATH (optional).** Instead of running the binary by
> path, install it into your Cargo bin directory:
>
> ```bash
> cargo install --path .
> ```
>
> After that, `pistachio` is on your PATH (assuming `~/.cargo/bin` is in it,
> which `rustup` sets up) and the examples below work without the
> `./target/release/` prefix. The embedded UI is baked in at build time, so build
> `ui/dist/` first if you want the dashboard.

## 2. Configure your wallet

The only required configuration is your wallet key:

```bash
export PISTACHIO_PRIVATE_KEY=0xyour_private_key
```

RPC works out of the box - Pistachio cycles through free public Base RPC endpoints
(llamarpc, publicnode, drpc, 1rpc) and fails over automatically. No paid account
is required to get started.

For meaningful or production use, configure your **own** RPC key (e.g. Alchemy):
the free public endpoints rate-limit (429) under real load, and a private endpoint
is what makes Pistachio reliable.

```bash
export BASE_RPC_URLS=https://base-mainnet.g.alchemy.com/v2/your-api-key
```

Contract addresses default to Morpheus mainnet and rarely need changing
(see [`docs/architecture/blockchain-stack.md`](architecture/blockchain-stack.md)).

## 3. Check readiness

```bash
./target/release/pistachio doctor
```

`doctor` verifies wallet, RPC connectivity, ETH balance, MOR balance, active
sessions, and reachable providers. Fix anything it flags before continuing.

## 4. Run it

**One-shot chat (CLI):**

```bash
./target/release/pistachio chat "Explain staking in one sentence" --model llama-3.3-70b
```

**Server + dashboard:**

```bash
./target/release/pistachio serve
# Dashboard + API at http://localhost:19377
```

The server exposes OpenAI- and Anthropic-compatible endpoints:

```bash
# OpenAI-compatible
curl http://localhost:19377/inference/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model":"llama-3.3-70b","messages":[{"role":"user","content":"hi"}]}'
```

**Use it with Claude Code** (Anthropic-compatible):

```bash
export ANTHROPIC_BASE_URL=http://localhost:19377/inference
claude
```

## How sessions work (the 30-second version)

You lock MOR to open a session; the contract converts the locked amount into session
*duration*. On the current network, compute price is effectively zero, so the **full
stake returns when the session closes** - the only real cost is ETH gas for the
open/close transactions. One session = one concurrent request lane; open more sessions
for more concurrency. Pistachio handles restaking and reclaiming automatically.

Full detail: [`docs/architecture/session-lifecycle.md`](architecture/session-lifecycle.md).

## Updating

There is no auto-update and nothing phones home. You update the same way you
installed: pull the latest source and rebuild.

```bash
cd pistachio
git pull

# Rebuild the binary
cargo build --release

# Rebuild the UI if you use the dashboard
cd ui && npm install && npm run build && cd ..

# If you installed it on your PATH, reinstall to pick up the new build
cargo install --path .
```

## Model names

Models can carry capability suffixes (`:web`, `:uncensored`, `:fast`, `:large`). Ask
for the base name (`qwen3-235b`) and Pistachio resolves the registered variant. These
are *different models*, not normalization - see the model docs for details.

## Troubleshooting

| Symptom | Cause / fix |
|---------|-------------|
| Blank dashboard | UI not built - run `cd ui && npm run build`. |
| `doctor` shows MOR/ETH = 0 | Fund your wallet with MOR + a little ETH on Base. |
| `HTTP 429` from RPC | Free RPC rate limit - Pistachio auto-rotates; set `BASE_RPC_URLS` for reliability. |
| "No active session" right after staking | 30s on-chain sync cooldown - the provider needs ~2 Base blocks to see the session. |
| Inference times out | Provider may be down - Pistachio retries across providers; check `doctor`. |

## Next steps

- [README](../README.md) - overview and feature list
- [CONTRIBUTING](../CONTRIBUTING.md) - build, test, feature flags, code layout
- [Architecture](architecture/README.md) - how the client is put together
- [Provenance](../README.md#provenance) - optional signed inference receipts
- [FORKING](FORKING.md) - distributing and rebranding your own fork
