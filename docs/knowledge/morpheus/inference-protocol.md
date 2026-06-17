# Morpheus Inference Protocol

Status: canonical high-level protocol map for Pistachio.

Morpheus inference has three layers:

1. **Base contracts** — MOR approval, session open/close, session enumeration.
2. **Discovery** — on-chain marketplace data provides provider endpoints, bids, model names, and wallet session views (read directly via RPC).
3. **Provider TCP** — MOR RPC messages sent directly to providers.

## Flow

```mermaid
flowchart TD
    a["wallet has MOR + ETH"] --> b["approve MOR to Diamond"]
    b --> c["openSession with provider bid"]
    c --> d["session id becomes available<br/>after provider/chain indexing"]
    d --> e["session.request to provider"]
    e --> f["session.prompt for each inference request"]
    f --> g["after expiry, closeSession"]
    g --> h["withdraw hold-bucket MOR if applicable"]
```

## Important Boundaries

- Morpheus chain state is the authority for wallet balances and session lifecycle. Pistachio reads it directly via RPC.
- Providers are independent TCP services with real quirks; see [provider-behavior.md](provider-behavior.md).

## Canonical Details

- Contracts and functions: [contracts.md](contracts.md)
- MOR staking/session economics: [session-economics.md](session-economics.md)
- TCP protocol: [mor-rpc.md](mor-rpc.md)
- Pistachio accounting: [../../architecture/pistachio/wallet-accounting.md](../../architecture/pistachio/wallet-accounting.md)
