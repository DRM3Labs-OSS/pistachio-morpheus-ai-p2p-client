# Architecture

Pistachio is a **single Rust binary** that speaks directly to the Morpheus
protocol. There is no proxy, router service, or off-chain database: ground truth
is the Base chain and the inference providers, and Pistachio reads both directly.

```mermaid
flowchart TD
    you([You / API]) --> pist["Pistachio<br/>CLI · HTTP server · embedded web UI"]
    pist -->|"chain plane — JSON-RPC"| chain["Base mainnet — Morpheus contracts<br/>sessions · bids · models · balances"]
    pist -->|"inference plane — MOR-RPC (TCP)"| prov["Morpheus providers<br/>direct inference"]
```

## The two planes

- **Chain plane (Base, JSON-RPC).** Sessions, marketplace bids, the model
  registry, and balances all live on-chain. Pistachio reads them directly through
  a resilient RPC failover pool (`crates/base-rpc/`) that cycles across endpoints
  with health tracking and backoff. Opening or closing a session is an on-chain
  transaction.
- **Inference plane (TCP, MOR-RPC).** Once a session is open, prompts go straight
  to the provider over a TCP connection — a new connection per request. Responses
  may be plaintext or ECIES-encrypted.

## Key flows

- **Startup** reads sessions, marketplace (providers + bids), model names, and
  balances from chain concurrently, then serves from that snapshot and refreshes
  in the background.
- **A chat request** resolves the model name (handling capability suffixes),
  selects an available session lane, sends the prompt to the provider over TCP,
  and returns the response in OpenAI/Anthropic-compatible shape.
- **Staking** locks MOR to open sessions; the plan manager restakes before expiry
  and reclaims closed sessions automatically.

## Docs

| Doc | What |
|---|---|
| [blockchain-stack.md](blockchain-stack.md) | How writes reach Base: alloy, the Diamond contract, nonce strategy, why batch staking is concurrent individual txs (not Multicall3). |
| [session-lifecycle.md](session-lifecycle.md) | Stake → cooldown → use → close, the close-report requirement, and reclaim. |
| [mor-rpc-protocol.md](mor-rpc-protocol.md) | The MOR-RPC TCP wire protocol: methods, framing, signing, ECIES, errors. |
| [concurrency-and-state.md](concurrency-and-state.md) | Sessions as lanes, the claim API, in-memory vs SQLite state, the core state machines, RPC failover. |

## Source layout

| Path | What |
|---|---|
| `src/contracts/` | Direct Base contract calls (sessions, bids, MOR token) |
| `src/session/`, `src/plan/` | Session lifecycle + automated staking (plan manager) |
| `src/morrpc/`, `src/provider/`, `src/inference/` | Provider protocol + inference path |
| `src/anthropic/` | Anthropic ↔ OpenAI translation (Claude Code support) |
| `src/routes/`, `src/serve/`, `src/ssr.rs` | HTTP server (`serve` feature) |
| `crates/base-rpc/` | Vendored resilient Base-RPC failover pool |
| `ui/` | React + Vite dashboard (embedded via `rust-embed`) |
| `model-catalog/` | Model registry (JSON) |

## Optional: provenance

Built with `--features provenance`, each inference response can carry an Ed25519
signed receipt. The signing implementation is the separately-licensed
`drm3-provenance` crate (not part of this MIT repo); the default build omits it
and signing is a no-op. See [README → Provenance](../../README.md#provenance).
