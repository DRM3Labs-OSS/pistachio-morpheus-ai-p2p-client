# Nonce Strategy: How Pistachio Manages On-Chain Transaction Ordering

## What a Nonce Is

Every Ethereum wallet has a nonce — an incrementing counter. Each transaction
must use the next sequential nonce. This prevents replay attacks and guarantees
ordering.

```
Wallet 0x8b54... current nonce on chain: 502

tx A: nonce=502 → valid, mines
tx B: nonce=503 → valid only after A mines
tx C: nonce=501 → "nonce too low", rejected
tx D: nonce=505 → sits in mempool waiting for 503 and 504
```

## Alloy's CachedNonceManager (what we use)

Source: `alloy-provider-0.8.3/src/fillers/nonce.rs:58-91`

```rust
struct CachedNonceManager {
    nonces: Arc<DashMap<Address, Arc<Mutex<u64>>>>
}

async fn get_next_nonce(&self, provider, address) -> u64 {
    let nonce = nonce_for_address.lock().await;  // serialize
    if first_time {
        *nonce = provider.get_transaction_count(address).await;  // read from chain
    } else {
        *nonce += 1;  // just increment locally
    }
    return *nonce;
}
```

**How it works:**
1. First tx: reads nonce from chain via RPC (e.g., 502)
2. Second tx: returns 503 (local increment, no RPC)
3. Third tx: returns 504 (local increment, no RPC)
4. The Mutex ensures concurrent callers get unique nonces

**What this means for concurrent staking:**
- 49 concurrent `openSession` calls → 49 nonces assigned in ~1ms total
- All 49 signed txs sent to RPC in parallel
- They hit the mempool together and mine in 1-2 Base blocks (~2-4s)

## The Risk: Nonce Gaps

If any tx in the batch fails AFTER nonce assignment but BEFORE mining:

```
Local counter: 550 (after assigning 502-550)
Chain reality:  502 mines, 503 mines, 504 REVERTS, 505-550 stuck

Problem: local counter says next nonce is 551
         chain only accepted up to 504
         505-550 are in mempool waiting for 504 to succeed
         but 504 reverted — it's gone
         
Result: all txs 505-550 are orphaned in the mempool
        they'll eventually time out (hours)
        all new txs with nonce >= 551 will fail "nonce too high"
```

## The Alternative: SimpleNonceManager

Source: `alloy-provider-0.8.3/src/fillers/nonce.rs:34-47`

```rust
async fn get_next_nonce(&self, provider, address) -> u64 {
    provider.get_transaction_count(address).pending().await
    //                                       ^^^^^^^^
    // Includes pending-but-not-mined txs in the count
}
```

**Slower** (1 RPC call per tx) but **resilient**:
- Asks the RPC "what nonce should I use next, including pending txs?"
- If a tx was dropped, the RPC knows and returns the correct nonce
- No local state to get out of sync

**Trade-off:** ~50ms per tx (RPC round-trip) vs ~0ms (local increment).
For 49 txs: ~2.5s total latency vs ~0ms. Acceptable for our use case.

## Our Strategy

### For staking (openSession): Use CachedNonceManager (current)

Why: openSession rarely reverts. The approval is pre-validated with the
provider. The only failure mode is insufficient MOR balance or expired
approval — both caught by pre-checks before the tx is sent.

Risk: if the RPC drops a tx from the batch (connection error, gas spike),
subsequent txs in that batch are orphaned. Mitigated by the auto nonce
reset on error (`auto_reset_nonce_on_error`).

### For closing (closeSession): Use CachedNonceManager (current)

Why: closeSession can fail (provider report rejected, contract state
changed). But each close is independent — a failed close doesn't affect
other closes. The auto reset recovers the nonce.

### Recovery: Auto Reset

When any tx error contains nonce-related strings ("nonce too low",
"nonce too high", "replacement transaction underpriced"), the signing
client is automatically reconstructed with a fresh CachedNonceManager
that re-reads the nonce from chain.

File: `src/client/signing.rs` (`auto_reset_nonce_on_error`, `reset_signing_client`)

### Manual escape hatch

`POST /admin/api/nonce/reset` — forces a signing client reconstruction.

## Concurrent Staking Design

For a batch stake of N models (e.g. via `POST /admin/api/sessions/batch`):

```
Phase 1: Get provider approvals (parallel TCP, ~2s)
  → N concurrent session.request calls
  → Each returns approval bytes + signature
  → These are just TCP calls, no nonce involved

Phase 2: Submit openSession txs (concurrent, ~4-6s)
  → N concurrent signing_client.open_session_with_approval() calls
  → CachedNonceManager assigns nonces K through K+N-1 under mutex
  → All N signed txs sent to RPC within ~100ms
  → All mine in 1-2 Base blocks (~2-4s)
  → Wait for all receipts (parallel polling)

Phase 3: Cooldown (30s)
  → Provider needs time to see sessions on-chain

Phase 4: Inference (parallel, ~10-30s)
  → N concurrent chat requests, each on its own session
  → Each request is self-contained: session ID + provider endpoint

Phase 5: Close sessions (concurrent, ~4-6s)
  → N concurrent close_session calls
  → Same nonce pattern as Phase 2
```

**Total: ~45-75 seconds for 49 models.**

### What Each "Stake Unit" Contains

Every model's lifecycle is self-contained. Conceptually (this is an
illustration, not a literal type), each unit carries:

```
StakeUnit {
  model: "glm-4.7"
  provider_address: "0xb399..."
  provider_endpoint: "provider.mor.org:3333"
  bid_id: "0x1039..."
  
  // From provider approval (Phase 1)
  approval: Vec<u8>
  approval_sig: Vec<u8>
  
  // From on-chain tx (Phase 2)
  session_id: "0xabc123..."
  stake_wei: U256
  expires_at: u64
  
  // From inference (Phase 4)
  response: Option<String>
  latency_ms: Option<u64>
  error: Option<String>
}
```

No shared mutable state between units except the nonce counter (which
is internal to alloy's CachedNonceManager mutex).
