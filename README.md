<p align="center">
  <img src="docs/assets/readme-banner.png" alt="Pistachio — Direct P2P AI Inference on Morpheus. Zero API Bills." width="100%" />
</p>

<p align="center">
  <a href="https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/actions/workflows/ci.yml">
    <img src="https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/actions/workflows/ci.yml/badge.svg" alt="CI" />
  </a>
  <a href="https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/releases">
    <img src="https://img.shields.io/badge/release-v1.0.0-10b981.svg?style=flat" alt="Release v1.0.0" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-MIT-10b981.svg?style=flat" alt="MIT License" />
  </a>
  <img src="https://img.shields.io/badge/rust-stable-f59e0b.svg?style=flat&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/network-Base%20Mainnet-3b82f6.svg?style=flat" alt="Base Mainnet" />
  <img src="https://img.shields.io/badge/RPC%20cost-%240%2Fmo-10b981.svg?style=flat" alt="$0/mo Base RPC" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/OpenAI-compatible-18181b.svg?style=flat&logo=openai&logoColor=34d399" alt="OpenAI Compatible" />
  <img src="https://img.shields.io/badge/Anthropic-Claude%20Code%20SSE-18181b.svg?style=flat&logo=anthropic&logoColor=34d399" alt="Anthropic SSE" />
  <img src="https://img.shields.io/badge/macOS-.app%20%2F%20.dmg-18181b.svg?style=flat&logo=apple&logoColor=white" alt="macOS Desktop App" />
  <img src="https://img.shields.io/badge/Linux-x86__64%20%7C%20ARM64-18181b.svg?style=flat&logo=linux&logoColor=f59e0b" alt="Linux Binaries" />
  <img src="https://img.shields.io/badge/Provider%20Node-OpenRouter%20%7C%20vLLM%20%7C%20Ollama-18181b.svg?style=flat" alt="Built-in Provider Node" />
</p>

<p align="center">
  <strong>Open-source single-binary Rust gateway, native macOS desktop app &amp; compute provider node for <a href="https://mor.org">Morpheus</a>.</strong><br />
  Stake refundable MOR on Base mainnet. Stream OpenAI &amp; Anthropic APIs direct over encrypted P2P TCP. Pay <code>$0/mo</code> for RPCs.
</p>

<p align="center">
  <a href="#download--install">Download</a> &middot;
  <a href="#about-morpheus-collateral-not-api-bills">About Morpheus</a> &middot;
  <a href="#dashboard--provider-showcase">Screenshots</a> &middot;
  <a href="#architecture">Architecture</a> &middot;
  <a href="#zero-cost-base-rpc-powered-by-drm3-rpc-pool">$0 Base RPC</a> &middot;
  <a href="#live-base-mainnet-benchmarks">Benchmarks</a> &middot;
  <a href="#robs-playbook--curated-auto-staker-plans">Rob's Playbook</a> &middot;
  <a href="#run-a-morpheus-provider-node">Provider Node</a> &middot;
  <a href="#documentation-hub">Docs</a>
</p>

<p align="center">
  <img src="docs/assets/divider.svg" alt="" width="100%" />
</p>

## About Morpheus: Collateral, Not API Bills

Most AI infrastructure forces a bad trade-off: pay compounding per-token API bills forever to centralized gateways, or buy and babysit racks of GPUs yourself.

**[Morpheus](https://mor.org)** flips the economics on Base mainnet:

- **Refundable MOR collateral replaces per-token fees.** You lock **MOR** tokens into the on-chain Morpheus Diamond (`SessionRouter`) to open dedicated concurrent inference lanes directly to GPU providers.
- **Providers are paid by protocol emissions, not your principal.** When your session closes cleanly with a provider-signed receipt, your MOR returns to your wallet (following the Base Diamond ~24h hold, which Pistachio withdraws back automatically).
- **Direct encrypted P2P compute.** Prompts travel directly from your machine to GPU providers over secp256k1-signed, ECIES-encrypted TCP — no central proxy reading your code or rate-limiting your agents.
- **Two-sided open network.** Anyone can **consume** compute by staking MOR, and anyone can **supply** compute (local GPUs, vLLM, Ollama, or OpenRouter/OpenAI upstreams) to earn Morpheus protocol MOR emissions.

Inspect live Base mainnet providers, bids, and sessions anytime on **[MorScan](https://morscan.io)**.

---

## Why Use Pistachio?

| Use Case | What Pistachio Gives You Out of the Box |
|---|---|
| **Coding Agents (`Claude Code`, `Cursor`, `Cline`, `Aider`)** | Drop-in OpenAI (`/inference/v1/chat/completions`) and token-live Anthropic (`/inference/v1/messages`) SSE endpoints with reasoning/thinking blocks and `10 MB` request headroom (`105K–143K` verified prompt tokens). |
| **Parallel Multi-Agent Swarms** | 1 session = 1 concurrent lane. Auto-Staker maintains 2 to 20+ live lanes, spills automatically across providers past 8 lanes (`PISTACHIO_MAX_LANES_PER_PROVIDER`), and rebalances continuously. |
| **Hands-Free Staking Lifecycle** | **Auto-Reclaim is ON by default** — closes expired sessions with provider-signed `session.report` receipts and automatically calls `withdrawUserStakes` as soon as Base Diamond's ~24h hold unlocks. |
| **`$0/mo` Base Mainnet Infrastructure** | 10-peer capability-aware free Base RPC fleet + Multicall3 read batching (~98% fewer calls) + cancel-safe singleflight TTL cache + local `pistachio rpc-proxy`. **No paid Alchemy or Infura key required.** |
| **Self-Hosted Team Gateway** | Single Rust binary or non-root Docker image (`uid 10001`) for Fly.io, VPS, or private VPC with constant-time `pst_` Bearer auth, CSRF protection, per-IP brute-force throttling, and optional public Demo Mode. |
| **Supply Compute & Earn MOR (`pistachio provider`)** | Turn any GPU (`vLLM`, `Ollama`) or API upstream (`OpenRouter`, `Together`, `Fireworks`, `OpenAI`) into a native Rust Morpheus Base mainnet provider node in 4 commands — zero Go dependencies. |

<p align="center">
  <img src="docs/assets/integrations-strip.svg" alt="Pistachio Integrations — Claude Code, Cursor, OpenAI/Anthropic SDKs, OpenRouter, Ollama, vLLM, macOS, Docker, Fly.io" width="100%" />
</p>

---

## Dashboard & Provider Showcase

<p align="center">
  <img src="docs/assets/dashboard-preview.png" alt="Pistachio macOS Desktop Dashboard — Live Lanes Bar, Gateway Endpoints, 10/10 Free RPC Fleet, Auto-Staker Rob's Playbook" width="100%" />
</p>

<p align="center">
  <em>Native macOS desktop window (<code>Pistachio.app</code>) &amp; embedded web dashboard (<code>:19377</code>): persistent Live Lanes Bar, 1-click OpenAI/Anthropic endpoint copy, 10-peer free Base RPC telemetry, and Auto-Staker · Rob's Playbook.</em>
</p>

<p align="center">
  <img src="docs/assets/chat-provider-preview.png" alt="Pistachio Live Chat & Provider Node Terminal Side-by-Side" width="100%" />
</p>

<p align="center">
  <em>Built-in Chat with available-only model filtering &amp; Quick-Stake shortcuts (left), alongside <code>pistachio provider serve</code> streaming ECIES-encrypted MOR-RPC sessions backed by OpenRouter / vLLM / Ollama (right).</em>
</p>

---

## Download & Install

### Option 1: macOS Desktop App (`.dmg`) — Recommended for Mac

Download **`Pistachio-v1.0.0-macos-arm64.dmg`** (Apple Silicon) or **`Pistachio-v1.0.0-macos-x86_64.dmg`** (Intel) directly from **[GitHub Releases](https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/releases)**, drag **Pistachio.app** to **Applications**, and open it.

- Native macOS window + menu bar status item (bundles the `pistachio` gateway binary + embedded obsidian dashboard).
- Auto-starts `http://127.0.0.1:19377`, opens straight into interactive setup mode, and shuts down cleanly on Quit.
- Also bundles the `pistachio` CLI inside `Pistachio.app/Contents/Resources/pistachio`.

### Option 2: Prebuilt CLI / Server Binary (macOS & Linux)

```bash
curl -fsSL https://raw.githubusercontent.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/main/scripts/install.sh | sh
pistachio serve
```

Downloads the release tarball directly from GitHub Releases and verifies `SHA256SUMS.txt` (zero npm or external package registry required).

### Option 3: Build from Source (60 Seconds)

Requires stable **Rust** ([rustup.rs](https://rustup.rs)) and **Node.js 22+** (optional — only needed to build the embedded web dashboard).

```bash
git clone https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client.git
cd pistachio-morpheus-ai-p2p-client

# 1. Build the embedded web dashboard (optional — skip for API-only server)
(cd ui && npm ci && npm run build)

# 2. Build the single release binary
cargo build --release --locked

# 3. Optional: package the native macOS .app, .zip, and .dmg locally
./packaging/macos/build-macos-app.sh --version 1.0.0

# 4. Run readiness check & start the gateway + dashboard on http://localhost:19377
export PISTACHIO_PRIVATE_KEY=0x...   # Base wallet funded with MOR + a little ETH for gas
./target/release/pistachio doctor
./target/release/pistachio serve
```

> **First run without a wallet?** Just launch `Pistachio.app` or run `./target/release/pistachio serve` and open `http://localhost:19377` — the dashboard starts in interactive setup mode and lets you explore live Base mainnet providers & bids immediately. There is **no DRM3 account, no NFT pass, no signup, and zero telemetry**.

### Point Your Tools at Pistachio

```bash
# OpenAI-compatible (streaming & non-streaming)
curl http://localhost:19377/inference/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"deepseek-v4-flash","stream":true,"messages":[{"role":"user","content":"Explain P2P inference in one sentence."}]}'

# Anthropic-compatible (Claude Code & Anthropic SDKs — token-live SSE)
export ANTHROPIC_BASE_URL=http://localhost:19377/inference
export ANTHROPIC_API_KEY=local-pistachio
```

Copy-paste runnable TypeScript, Python, curl, and Claude Code examples live in [`examples/`](examples/).

<p align="center">
  <img src="docs/assets/divider.svg" alt="" width="100%" />
</p>

## Architecture

<p align="center">
  <img src="docs/assets/architecture-banner.png" alt="Pistachio Architecture — Apps to Pistachio Gateway to Morpheus GPU Providers and Base Mainnet Diamond" width="100%" />
</p>

### Refundable MOR Session Lifecycle (Auto-Staker + Auto-Reclaim + Auto-Withdraw)

```mermaid
flowchart LR
    W["Liquid Wallet<br/>MOR + Base ETH"] -->|"1. openSession(bidId, stake)"| A["Active P2P Lane<br/>~30s sync -> ECIES TCP"]
    A -->|"2. Stream OpenAI / Anthropic SSE"| U["Your Apps & Agents<br/>171 tok/s single · 439 tok/s swarm"]
    A -->|"3. Natural Expiry"| R["Auto-Reclaim (ON by default)<br/>Fetch provider-signed session.report"]
    R -->|"4. Non-dispute closeSession"| H["Base Diamond Hold<br/>~24h getUserStakesOnHold"]
    H -->|"5. Auto-Withdraw sweep"| W
```

### Provider Node Compute Bridge (`pistachio provider`)

```mermaid
flowchart LR
    C["Morpheus Consumer<br/>(Pistachio or Go router)"] -->|"Signed MOR-RPC TCP (:3333)<br/>go-ethereum ECIES + ECDSA"| P["pistachio provider serve<br/>Base Diamond session check<br/>max_concurrent gate"]
    P -->|"HTTPS /v1/chat/completions<br/>model rewrite + headers"| O["Upstream Compute<br/>OpenRouter · Ollama · vLLM<br/>Together · Fireworks · OpenAI"]
    O -->|"Token-live SSE"| P
    P -->|"ECIES-encrypted chunks +<br/>signed 224B session.report"| C
    P -.->|"Earn Morpheus Compute<br/>MOR Emissions"| B["Base Mainnet Diamond"]
```

---

## Zero-Cost Base RPC (Powered by `drm3-rpc-pool`)

On-chain staking clients normally burn through free RPC tiers with `429 Too Many Requests` within minutes. Pistachio pairs DRM3's open-source **[`drm3-rpc-pool`](https://github.com/DRM3Labs-OSS/drm3-rpc-pool)** failover crate ([crates.io](https://crates.io/crates/drm3-rpc-pool)) with Base-specific Multicall3 batching and singleflight caching so self-hosters pay **`$0/mo`** for Base mainnet RPCs:

| Layer | Powered By | What It Does |
|---|---|---|
| **10-Peer Capability-Aware Fleet** | [`drm3-rpc-pool`](https://github.com/DRM3Labs-OSS/drm3-rpc-pool) | Load-balances across 10 verified free Base endpoints (`publicnode`, `drpc`, `1rpc`, `tenderly`, `blockpi`, `thirdweb`, `mainnet.base.org`, `nodies`, `blast`, `merkle`) with per-peer `max_rps = 4`, `max_in_flight = 2`, automatic cooldowns, and `eth_getLogs` routing strictly to log-capable peers. |
| **Multicall3 Read Batching** | Pistachio | Batches marketplace provider/bid sync and 100-session reads into single `eth_call`s — syncing 47 providers & 632 bids in **`< 2s`** (~98% fewer RPC calls). |
| **Cancel-Safe Singleflight Cache** | Pistachio | Coalesces concurrent identical reads with TTL caching and an RAII `InflightGuard` so cancelled callers never deadlock waiters and dashboard tabs never hammer upstream nodes. |
| **Pooled Alloy Writes** | Pistachio + `drm3-rpc-pool` | Routes EIP-1559 reads & transaction broadcasts across all 10 peers while preserving EVM revert reasons without poisoning healthy peers. |
| **Built-in Local RPC Proxy** | Pistachio | Run `pistachio rpc-proxy --listen 127.0.0.1:8545` to share the exact same cached 10-peer pool with your own scripts, provider nodes, or wallets. |

Need custom private endpoints? Set `BASE_RPC_URLS` or configure priority order in **Settings > RPC** anytime.

---

## Live Base Mainnet Benchmarks

> *All provider rates, uptime observations, and throughput numbers below were measured live on Base mainnet **at the time of this writing (December 2026)** and will naturally evolve as Morpheus providers join, reprice, or scale capacity. Check live network state anytime on [MorScan](https://morscan.io).*

All measurements were captured end-to-end through Pistachio's live gateway on Base mainnet using a non-repetitive telemetry corpus with **3 unique start / mid / end (`S/M/E`) audit needles**:

| Model & Verified Provider | Live Bid Rate | Small OpenAI / Anthropic SSE | Verified Real Context | Recall (`S/M/E`) |
|---|---:|---|---:|:---:|
| **`deepseek-v4-flash`** (`bartly.eth64.de`) | `0.1438 MOR/d` | `~3.6s–4.2s` | **`105,084` tok** (`6.38s`) | **100% (3/3)** |
| **`GLM 5.3 Flash`** (`bartly.eth64.de`) | `0.4783 MOR/d` | `~2.4s–2.8s` | **`119,575` tok** (`7.98s`) | **100% (3/3)** |
| **`Qwen 3 Coder 30B`** (`5.161.177.217`) | `0.9600 MOR/d` | `765ms` / `719ms` | **`143,078` tok** (`17.9s`) | **100% (3/3)** |
| **`glm-5.2`** (`bartly.eth64.de`) | `1.3052 MOR/d` | `~2.8s–4.3s` | **`119,622` tok** (`8.50s`) | **100% (3/3)** |

### Concurrency & Sustained Speed High-Water Marks (`bartly.eth64.de`)

- **Clean Concurrency HWM:** **`8 / 8` simultaneous lanes (100% pass, `0` errors)** → `382.0 tok/s` aggregate; **`439.4 tok/s`** peak at 10 lanes.
- **Sustained Single-Lane Output HWM:** **`171.3 tok/s`** sustained across **`4,937` generated tokens** (`19,729` chars in `28.8s`).
- **Automatic Provider Spillover:** `PISTACHIO_MAX_LANES_PER_PROVIDER` (default `8`) automatically spills larger swarms across multiple healthy providers so single hosts never hit `502 no capacity`.

Full methodology, staking math, Base Diamond ~24h hold guide, and raw tables: **[Staking Economics & Mainnet Benchmarks](docs/runbooks/staking-economics.md)**.

---

## Rob's Playbook & Curated Auto-Staker Plans

Pistachio ships with **3 curated, live-verified stock plans** anchored on the highest-uptime Base mainnet providers we tested **at the time of this writing (December 2026)** (custom user plans are always preserved, and you can swap models/providers anytime in the dashboard):

| Plan | Mode | Allocation | Best For |
|---|---|---|---|
| **Rob's Playbook** *(default)* | Percentage (`3 MOR/lane`) | `50%` DeepSeek V4 Flash · `30%` GLM 5.3 Flash · `20%` Qwen 3 Coder 30B | Balanced daily driver from `15 MOR` to `100+ MOR` with continuous rebalancing |
| **DeepSeek V4 Flash Starter** | Fixed (`2 × 3 MOR`) | `2` lanes DeepSeek V4 Flash (`~1.5h/lane` on `bartly.eth64.de`) | Modest `10–35 MOR` wallets — instant chat & API readiness |
| **Frontier Swarm** | Fixed (`16 × 5 MOR`) | `8×` DeepSeek V4 Flash · `4×` GLM 5.3 Flash · `4×` Qwen 3 Coder 30B | Parallel coding agents & high-concurrency team gateways (`100+ MOR`) |

---

## Run a Morpheus Provider Node

Want to **supply compute** onto the Morpheus Base mainnet marketplace and earn MOR protocol compute emissions? Pistachio includes a native, zero-Go **MOR-RPC TCP Provider Node** (`pistachio provider`) that proxies any OpenAI-compatible upstream — including **OpenRouter**, **Ollama**, **vLLM**, **Together**, **Fireworks**, or **OpenAI**:

```bash
# 1. Generate a starter provider.toml (supports OpenRouter extra headers + model rewrites)
pistachio provider init --path provider.toml

# 2. Local dry-run test against OpenRouter (zero gas, zero MOR required)
PROVIDER_PRIVATE_KEY="0x..." \
UPSTREAM_API_KEY="sk-or-..." \
pistachio provider serve \
  --listen 127.0.0.1:3333 \
  --health-listen 127.0.0.1:3334 \
  --upstream-url https://openrouter.ai/api/v1 \
  --upstream-model deepseek/deepseek-chat-v3-0324 \
  --morpheus-model deepseek-v4-flash \
  --skip-chain-verify

# 3. Go live on Base mainnet (register provider + post a model bid + serve)
pistachio provider register --config provider.toml --endpoint my-node.example.com:3333 --stake 100
pistachio provider post-bid --config provider.toml --model deepseek-v4-flash --price-per-day 0.25
pistachio provider serve --config provider.toml
```

Full operator setup, OpenRouter/vLLM/Ollama configs, TLS/firewall guide, and verification checklist: **[Running a Morpheus Provider Node](docs/runbooks/running-a-provider.md)**.

---

## CLI Reference & Security

| Command | What It Does |
|---|---|
| `pistachio serve` | Start the OpenAI/Anthropic gateway + embedded obsidian dashboard (`:19377`) |
| `pistachio doctor` | Verify wallet, 10-peer Base RPC fleet, ETH gas, MOR balance, and live provider reachability |
| `pistachio chat "hi" --model deepseek-v4-flash` | Run interactive or one-shot inference straight from your terminal |
| `pistachio benchmark --url http://localhost:19377` | Benchmark provider TTFT, throughput, concurrency, and 100K+ context recall |
| `pistachio rpc-proxy --listen 127.0.0.1:8545` | Expose Pistachio's 10-peer cached free Base RPC pool locally |
| `pistachio provider <init\|serve\|status\|register\|post-bid\|delete-bid>` | Run an OpenAI/OpenRouter/vLLM-proxying Morpheus compute provider node |

### Hardened Security Posture

- **CSRF & Origin Protection:** Every wallet-moving admin route requires a per-process `X-Pistachio-CSRF` token (`GET /admin/api/csrf`) or a valid gateway Bearer key (`tests/csrf_guard.rs`).
- **Brute-Force Hardening:** Constant-time API key comparison + per-IP rate limiting on `/auth/login` (`5/min`) and Bearer auth (`20/min`).
- **Optional Public Demo Mode:** Set `GATEWAY_DEMO_MODE=true` to serve a static landing page + rate-limited Chat while keeping all wallet and staking routes locked behind `GATEWAY_API_KEY`.
- **Unprivileged Container:** Multi-stage [`Dockerfile`](Dockerfile) runs as non-root `uid 10001`.

---

## Documentation Hub

| Category | Guides & References |
|---|---|
| **Getting Started & Operations** | [Getting Started](docs/runbooks/getting-started.md) · [Staking Economics & Benchmarks](docs/runbooks/staking-economics.md) · [Running a Provider Node](docs/runbooks/running-a-provider.md) · [Deploying (Fly.io / Docker / VPC)](docs/runbooks/deploying.md) · [Releasing & macOS App Build](docs/runbooks/releasing.md) |
| **Architecture** | [Architecture Overview](docs/architecture/README.md) · [Blockchain & RPC Stack](docs/architecture/blockchain-stack.md) · [MOR-RPC TCP & ECIES Protocol](docs/architecture/mor-rpc-protocol.md) · [Session Lifecycle](docs/architecture/session-lifecycle.md) · [Concurrency & State](docs/architecture/concurrency-and-state.md) |
| **Security & Known Issues** | [Known Issues, Gotchas & Lessons Learned](docs/security/gotchas.md) · [Threat Model](docs/security/threat-model.md) · [Security Policy](SECURITY.md) |
| **Product & Contributing** | [Product Overview](docs/product/overview.md) · [Design Decisions](docs/product/decisions.md) · [Forking Guide](docs/product/forking.md) · [Examples](examples/) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) |

---

## License & Attribution

Released under the **[MIT License](LICENSE)** &copy; DRM3 Labs Corp.

Created by **[@robertjchristian](https://github.com/robertjchristian)**.
