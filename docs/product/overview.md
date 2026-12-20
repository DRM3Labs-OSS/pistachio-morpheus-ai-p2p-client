# Pistachio - Product Overview

Pistachio is a single Rust binary that connects you to decentralized AI inference
on the [Morpheus](https://mor.org) network (Base mainnet). It is both a **CLI**
and an **HTTP server** with an embedded web dashboard. It talks **directly** to
the Morpheus smart contracts (via JSON-RPC) and to inference providers (via the
MOR-RPC TCP protocol). There is no proxy, no router service, and no off-chain
database.

```mermaid
flowchart LR
    you([you]) --> pist["Pistachio<br/>(CLI / server, localhost:19377)"]
    pist -->|JSON-RPC| chain["Base mainnet - Morpheus contracts<br/>sessions · bids · models · balances"]
    pist -->|"MOR-RPC (TCP)"| prov["Morpheus providers<br/>(inference)"]
```

## How it works

1. Pistachio runs locally on your machine.
2. It stakes MOR to open sessions with providers on the Base chain.
3. It routes your prompts directly to providers over the MOR-RPC protocol.
4. It returns responses through an OpenAI- and Anthropic-compatible HTTP API.

Your private key never leaves your machine. No cloud broker, no middleman.

## Access model - wallet is identity

**Your wallet is your identity.** There is no account, no signup, no API keys in
local mode, no NFT and no access pass. If your wallet holds MOR on Base, you can
stake it to open inference sessions.

| Requirement | What it does |
|---|---|
| **Wallet (private key)** | Your identity on the network. |
| **MOR on Base** | Collateral staked to open sessions. Returned when the session closes. Your staking capacity is simply how much MOR you hold. |
| **ETH on Base** | Gas for the open/close transactions. A few dollars is plenty. |

There is no anonymous browse mode: no wallet means no access.

## Economics - MOR is collateral, not payment

This is how the Morpheus protocol works, not a Pistachio policy - every Morpheus
client behaves this way. When you open a session, your MOR is **locked** in the
Morpheus contract as a deposit, not spent. Providers are compensated by Morpheus protocol emissions, not
from your stake. When a session closes normally, your stake returns to your
wallet.

> **Caveat:** "100% returns" is the design intent. We once observed a close
> return slightly less than the stake (~0.3%), but this is not confirmed as an
> inherent protocol fee and is likely config/provider-specific. Either way, give
> any unattended auto-staker a minimum-balance guard. See
> [../security/gotchas.md](../security/gotchas.md) ("Auto-staker stake drift").

Your only obvious recurring cost is ETH gas for the open/close transactions.

**Session duration scales with stake.** Locking more MOR per session buys a
longer session and cuts the number of open/close cycles (and therefore gas and
per-close fees). Exact durations depend on live network state
(`computeBalance`, `totalMORSupply`).

## Concurrency

**One session is one concurrent request lane.** Want N parallel requests? Open N
sessions. The plan manager (auto-staker) can keep a target number of sessions
open per model automatically. Note that staking N sessions does **not** guarantee
a provider can serve N concurrent prompts - backend capacity is separate and
opaque (see [../security/gotchas.md](../security/gotchas.md)).

## Interfaces

- **Web dashboard** at `http://localhost:19377` - model catalog with health,
  wallet balances, active sessions, live inference logs, marketplace view.
- **OpenAI-compatible API** - `POST /inference/v1/chat/completions`.
- **Anthropic-compatible API** - `POST /inference/v1/messages`; point Claude
  Code at it with `export ANTHROPIC_BASE_URL=http://localhost:19377/inference`.
- **CLI** - `pistachio chat`, `doctor`, `benchmark`, `session`, `wallet`, etc.

## Headless / server operation

The same binary runs headless on Linux (systemd, Docker, Fly.io, bare metal).
A dedicated low-balance hot wallet plus `pistachio serve` runs indefinitely and
auto-restakes expiring sessions.

> **Single instance only.** The operation registry, session pool, and lane
> manager are in-memory. Running multiple instances against the same wallet
> causes split-brain. Use one container, one process.

## Streaming

Provider traffic **streams** (v0.32.0, merged to main 2026-09-07). The provider
sends chunks over TCP; each is decrypted under rolling deadlines (90s to the first
chunk, 120s of inactivity mid-stream, a 900s ceiling). Callers that ask for
`stream: true` get token-live SSE with a `_pistachio` metadata event carrying real
usage at the end; non-streaming callers get the reassembled response in the same
shape as before. Any streaming failure falls back to the buffered read. Kill
switch: `PISTACHIO_STREAM_READS=0`.
