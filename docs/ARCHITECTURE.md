# Architecture

Pistachio is a **single binary** that speaks directly to the Morpheus protocol. There
is no proxy, router service, or intermediate cache: ground truth is the Base chain and
the inference providers, and Pistachio reads both directly.

```
                 ┌─────────────────────────────────────────┐
   You / API ───▶│                Pistachio                 │
                 │  CLI · HTTP server · embedded web UI      │
                 └───────┬───────────────────────┬──────────┘
                         │ JSON-RPC              │ MOR RPC (TCP)
                         ▼                       ▼
                  Base mainnet            Morpheus providers
              (Morpheus contracts)        (direct inference)
```

## The two planes

**Chain plane (Base, via JSON-RPC).** Sessions, marketplace bids, model registry, and
balances all live on-chain. Pistachio reads them directly through a resilient RPC pool
(`crates/base-rpc/`) that fails over across endpoints with backoff and health tracking.
Opening or closing a session is an on-chain transaction.

**Inference plane (TCP, MOR RPC).** Once a session is open, prompts go straight to the
provider over a TCP connection using the MOR RPC protocol — a separate connection per
request. Responses may be plaintext or ECIES-encrypted.

## Key flows

- **Startup** reads sessions, marketplace (providers + bids), model names, and balances
  from chain concurrently, then serves from that snapshot and refreshes in the
  background.
- **A chat request** resolves the model name (handling capability suffixes), picks an
  available session lane, sends the prompt to the provider over TCP, and streams the
  response back in OpenAI/Anthropic-compatible shape.
- **Staking** locks MOR to open sessions; the plan manager restakes before expiry and
  reclaims closed sessions automatically.

## Deeper references

| Topic | Doc |
|-------|-----|
| Session lifecycle (open/close, duration, reclaim) | [session-lifecycle.md](architecture/session-lifecycle.md) |
| On-chain session/bid data model | [session-schema.md](architecture/session-schema.md) |
| Concurrency / lanes | [provider-concurrency.md](architecture/provider-concurrency.md) |
| MOR RPC protocol | [pistachio-morpheus-protocol.md](architecture/pistachio-morpheus-protocol.md) |
| Streaming over TCP | [streaming-tcp-prefactor.md](architecture/streaming-tcp-prefactor.md) |
| Transaction nonce strategy | [nonce-strategy.md](architecture/nonce-strategy.md) |
| Chain/contract stack | [blockchain-stack.md](architecture/blockchain-stack.md) |
| State machines | [state-machines.md](architecture/state-machines.md) |
| Known protocol limitations | [../docs/known-issues/provider-limitations.md](known-issues/provider-limitations.md) |

## Optional: provenance

When built with `--features provenance`, each inference response can carry an Ed25519
signed receipt. The signing implementation lives in the separately-licensed
`drm3-provenance` crate (not part of this MIT repo); the default build omits it and
signing is a no-op. See [README → Provenance](../README.md#provenance).
