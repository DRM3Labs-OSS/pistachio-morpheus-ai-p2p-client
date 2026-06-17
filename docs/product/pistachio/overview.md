# Pistachio — Product Overview

## What Is Pistachio?

Pistachio is a local AI gateway that connects you to decentralized AI on the Morpheus network. One binary that runs on your machine, gives you a dashboard, and lets you use AI models without centralized providers.

Think of it like Docker Desktop, but for AI inference.

## How It Works

```
You → Pistachio (localhost:19377) → Morpheus Network → AI Providers
```

1. **Pistachio runs locally** on your machine
2. **Stakes MOR tokens** to open sessions with AI providers on Base chain
3. **Routes your prompts** directly to providers via the MOR RPC protocol
4. **Returns responses** through an OpenAI-compatible HTTP API

Your private key never leaves your machine. No cloud broker. No middleman.

## Key Features

### Dashboard
Full web UI at `localhost:19377` with:
- Real-time model catalog with health status
- Wallet balances (MOR, ETH on Base)
- Active staking sessions
- Live inference logs
- Provider marketplace

### OpenAI-Compatible API
Drop-in replacement for OpenAI:
```bash
curl http://localhost:19377/inference/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model": "llama-3.3-70b", "messages": [{"role": "user", "content": "Hello!"}]}'
```

Provider traffic is currently non-streaming. Pistachio can expose OpenAI-compatible response shapes to local clients, but native MOR RPC streaming remains tracked as a protocol issue.

### Claude Code Integration
Use Pistachio as a backend for Claude Code:
```bash
export ANTHROPIC_BASE_URL=http://localhost:19377/inference
claude
```

### CLI Chat
Chat directly from terminal:
```bash
pistachio chat "What is Morpheus?" --model qwen3-235b
```

### Session Balancer
Automatic session lifecycle management:
- Opens sessions before they expire (zero downtime)
- Reclaims MOR from expired sessions
- Balances stake across multiple models

## Access Model

**Your wallet is your identity.** No API keys in local mode. No accounts, no
passwords, no pass, no signup.

| Requirement | What It Does |
|-------------|-------------|
| **Wallet** | Your identity on the network. Configure via `pistachio config set private-key` or the desktop app |
| **MOR on Base** | Staked for inference sessions. Returned when the session closes. Your staking capacity is simply how much MOR you hold |
| **ETH on Base** | Gas for staking transactions. $5-10 is plenty |

There is no anonymous browse mode: no wallet means no access.

## Available Models

The Morpheus marketplace has 50+ models across every size class — from 3B parameter flash models for bulk classification to 480B parameter frontier models for complex reasoning. Pistachio shows all registered models in its marketplace view with real-time health status.

### Small / Flash Models (fast, cheap, bulk work)

| Model | Parameters | Use case |
|---|---|---|
| LLaMA 3.2 3B | 3B | Classification, extraction, tagging |
| Qwen 3.5 9B | 9B | Fast Q&A, summarization |
| Mistral 3.1 24B | 24B | General-purpose, good speed/quality |
| Gemma 4 26B | 26B | Google's efficient model |
| Gemma 4 31B | 31B | Slightly larger Gemma variant |
| GLM 4.7 Flash | ~7B | Zhipu's speed-optimized model |
| Qwen 3.5 35B (A3B active) | 35B MoE | Sparse model, fast inference |
| DeepSeek V4 Flash | ~20B | DeepSeek's speed tier |

### Mid / Large Models (quality, reasoning)

| Model | Parameters | Use case |
|---|---|---|
| LLaMA 3.3 70B | 70B | Meta's workhorse open model |
| DeepSeek R1 70B | 70B | Reasoning-focused (also available in TEE) |
| Qwen 3 Next 80B | 80B | Alibaba's next-gen mid-range |
| GPT-OSS 120B | 120B | Open-source GPT-class |
| DeepSeek V4 Pro | ~200B+ | DeepSeek's flagship |
| Qwen 3 235B | 235B | Alibaba's large reasoning model |
| Kimi K2.6 | Large | Moonshot AI's latest |

### Frontier / Specialized

| Model | Parameters | Use case |
|---|---|---|
| Qwen 3 Coder 480B (A35B active) | 480B MoE | Code generation, 35B active params |
| Hermes 3 LLaMA 405B | 405B | Nous Research fine-tune |
| MiniMax M2.5 / M2.7 | Large | MiniMax's latest models |
| text-embedding-bge-m3 | — | Embedding model for search/RAG |

### Capability Suffixes

Models support capability suffixes that indicate distinct provider configurations.
Pistachio recognizes the following suffixes (`src/model/mod.rs`):

- `:web` — Web search, scraping, and tool use enabled
- `:uncensored` — Uncensored variant
- `:fast` — Speed-optimized
- `:large` — Larger variant

These are separate marketplace registrations with different capabilities — not display labels. A `:web` model can do things the base model cannot.

**Model coverage is growing.** New providers register models continuously. The marketplace view in Pistachio shows all currently registered models with real-time availability.

## Economics

**MOR is collateral, not payment. Your full stake returns when the session closes.**

Providers are compensated by Morpheus protocol emissions (the shared funding pool), not from your stake. You lock MOR to prove you have skin in the game; the protocol pays the provider on your behalf. When your session closes normally, 100% of your MOR returns to your wallet.

**Your only real cost is ETH gas** for open/close transactions on Base — fractions of a cent per transaction.

| What you pay | Amount | When |
|---|---|---|
| MOR stake (returned) | 10-500 MOR per session | Locked during session, returned on close |
| ETH gas | ~$0.01 per transaction | Each open/close cycle |

**Concurrency:** 1 session = 1 concurrent request lane. Want 5 parallel requests? Open 5 sessions. Pistachio's plan manager handles this automatically.

**Session duration** depends on how much MOR you lock:

| Stake | Session lasts | MOR returned |
|---|---|---|
| 10 MOR | ~23 minutes | 10 MOR (100%) |
| 50 MOR | ~2 hours | 50 MOR (100%) |
| 100 MOR | ~3.8 hours | 100 MOR (100%) |
| 500 MOR | ~19 hours | 500 MOR (100%) |

Longer sessions = fewer restake cycles = less ETH gas. Staking more MOR per session buys a longer session and cuts the number of open/close cycles you pay gas for.

### Cost Comparison vs. Traditional APIs

| Provider | Model | Cost per 1M tokens |
|---|---|---|
| OpenRouter | LLaMA 70B | ~$0.80 |
| OpenRouter | Qwen 235B | ~$1.20 |
| **Pistachio** | **Any model** | **~$0.00 (gas only)** |

With Pistachio, inference itself is free. Your MOR is collateral that returns in full. The only consumed resource is ETH gas (~$0.01 per session cycle). At scale, this is orders of magnitude cheaper than per-token API pricing.

**This is not "OpenRouter with crypto friction."** OpenRouter charges per token. Pistachio charges nothing per token — your cost is a fraction of a cent in gas per session, regardless of how many tokens you process during that session.

### MOR Price Volatility Risk

MOR is a volatile crypto asset, but the price risk during staking is minimal:

- **Sessions last minutes to hours**, not days or weeks. Your MOR exposure is short-duration.
- **Stake returns immediately** on normal session close. No multi-day lockup.
- **Auto-restake handles lifecycle** — you don't need to time the market. Sessions open and close automatically.
- **Only early close triggers a hold** (24 hours). Pistachio avoids early closes by default.

The practical risk: MOR could move a few percent during a 2-hour session. On 50 MOR (~$65 at current prices), that's $1-2 of potential price movement — still cheaper than the inference would cost on a paid API.

See [accounting model](accounting-model.md) and [session economics](../../knowledge/morpheus/session-economics.md) for the full math.

## Headless / Server Operation

Pistachio runs as a headless daemon on any Linux server. No GUI required.

```bash
pistachio config set private-key    # dedicated hot wallet recommended
pistachio config set rpc-url https://base-mainnet.g.alchemy.com/v2/YOUR_KEY
pistachio serve                     # runs indefinitely, auto-restakes sessions
```

**Recommended server pattern:**
- Dedicated low-balance hot wallet (only the MOR you need for staking + ETH for gas)
- `pistachio serve` in a systemd unit or Docker container
- Multiple concurrent sessions for parallel request capacity
- Plan manager auto-restakes expiring sessions — no manual intervention

Pistachio is used in production as a headless inference backend on both Fly.io and bare-metal Linux.

## Architecture

```
┌─────────────────────────────────┐
│  Pistachio Binary (single file)  │
│                                 │
│  ┌──────────┐  ┌──────────────┐ │
│  │ React UI │  │ Axum Server  │ │
│  │(embedded)│  │ Port 19377   │ │
│  └──────────┘  └──────────────┘ │
│        │              │         │
│  ┌─────┴──────────────┴───────┐ │
│  │     Morpheus SDK Core      │ │
│  │  Sessions · Lanes · RPC    │ │
│  └────────────────────────────┘ │
│              │                  │
└──────────────┼──────────────────┘
               │
    ┌──────────┴──────────┐
    │  Base Chain (L2)    │
    │  Smart Contracts    │
    └──────────┬──────────┘
               │
    ┌──────────┴──────────┐
    │   AI Providers      │
    │   (MOR RPC Protocol)│
    └─────────────────────┘
```
