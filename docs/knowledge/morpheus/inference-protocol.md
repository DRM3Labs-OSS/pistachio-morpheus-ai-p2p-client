# Morpheus Inference Protocol

Status: canonical high-level protocol map for Pistachio.

Morpheus inference has three layers:

1. **Base contracts** — MOR approval, session open/close, session enumeration.
2. **Discovery** — on-chain marketplace data provides provider endpoints, bids, model names, and wallet session views (read directly via RPC).
3. **Provider TCP** — MOR RPC messages sent directly to providers.

## Flow

```text
wallet has MOR + ETH
  -> approve MOR to Diamond
  -> openSession with provider bid
  -> session id becomes available after provider/chain indexing
  -> session.request to provider
  -> session.prompt for each inference request
  -> after expiry, closeSession
  -> withdraw hold-bucket MOR if applicable
```

## Important Boundaries

- Morpheus chain state is the authority for wallet balances and session lifecycle. Pistachio reads it directly via RPC.
- Providers are independent TCP services with real quirks; see [provider-behavior.md](provider-behavior.md).

## Canonical Details

- Contracts and functions: [contracts.md](contracts.md)
- MOR staking/session economics: [session-economics.md](session-economics.md)
- TCP protocol: [mor-rpc.md](mor-rpc.md)
- Pistachio accounting: [../../architecture/pistachio/wallet-accounting.md](../../architecture/pistachio/wallet-accounting.md)
