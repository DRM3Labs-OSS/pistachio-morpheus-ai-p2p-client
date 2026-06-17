# Blockchain Stack: How Pistachio Talks to the Chain

Everything from "user clicks Stake" to "session exists on Base mainnet."

## The Layers

```mermaid
flowchart TD
    u["User clicks &quot;Stake 5 MOR on glm-4.7&quot;"]
    ui["Pistachio UI<br/>POST /admin/api/sessions {model, stake}"]
    srv["Pistachio Rust Server<br/>1. Find bid in marketplace cache<br/>2. TCP to provider: session.request → approval bytes + signature<br/>3. On-chain tx: openSession(...) via alloy (build, sign, send)"]
    alloy["Alloy (Rust library)<br/>Builds calldata · signs with wallet key<br/>Assigns nonce (CachedNonceManager)<br/>Sends over HTTP to RPC · waits for receipt"]
    rpc["RPC endpoint (HTTP)<br/>Receives eth_sendRawTransaction<br/>Forwards to Base L2 sequencer · returns tx hash<br/>Later: eth_getTransactionReceipt"]
    chain["Base L2 Chain<br/>Sequencer includes tx in next block<br/>EVM executes openSession() on Diamond<br/>Diamond proxy delegates to SessionRouter<br/>SessionRouter validates + creates session<br/>Emits SessionOpened(...) · block confirmed (~2s)"]
    u --> ui --> srv --> alloy --> rpc --> chain
```

## What is Alloy?

**Alloy** is the Rust library for Ethereum. It replaces the older `ethers-rs`.
Think of it as "web3.js but for Rust." Version: 0.8 (in our Cargo.toml).

What it does for us:
- **ABI encoding**: converts Rust function calls into EVM calldata bytes
- **Transaction signing**: signs with the wallet's private key (secp256k1)
- **Nonce management**: CachedNonceManager tracks which nonce to use next
- **Gas estimation**: estimates gas needed for the transaction
- **RPC transport**: sends JSON-RPC calls over HTTP to Alchemy
- **Receipt polling**: waits for the transaction to be mined and returns the receipt

Key types in our code:
- `RootProvider` — the base HTTP connection to the RPC
- `SigningProvider` — RootProvider + wallet signer + nonce manager + gas filler
- `ProviderBuilder` — builds the provider stack with fillers

File: `src/contracts/signing/mod.rs` (`SigningProvider` type definition and construction)

## What is a Nonce?

Every Ethereum account has a **nonce** — a counter that increments with each
transaction. It prevents replay attacks and enforces ordering.

```
Wallet: 0x8b54...6860
Nonce:  502  (next tx must use nonce 502)

tx A: nonce=502 → mines first
tx B: nonce=503 → mines after A
tx C: nonce=504 → mines after B
```

If you send tx B (nonce=503) before tx A (nonce=502) mines, tx B sits in
the mempool waiting for A. If A is dropped (gas too low), B is stuck forever.

**CachedNonceManager** (alloy built-in):
- Reads the nonce from chain once (`eth_getTransactionCount`)
- Increments locally for each subsequent tx
- Per-address mutex ensures concurrent txs get unique sequential nonces
- If a tx drops, the local counter is ahead of chain → subsequent txs fail
- Fix: reconstruct the signing client (re-reads nonce from chain)

File: `src/contracts/signing/mod.rs` (nonce filler setup and signing-client construction)

## What is the Diamond Contract?

The Morpheus protocol uses the **EIP-2535 Diamond** pattern. One contract
address (`0x6aBE1d282f72B474E54527D93b979A4f64d3030a`) that delegates calls
to different **facets** (sub-contracts) based on the function selector.

```mermaid
flowchart LR
    d["Diamond (0x6aBE...)"]
    d --> sr["SessionRouter facet<br/>openSession · closeSession · getSession"]
    d --> mp["Marketplace facet<br/>getBid · getActiveBids"]
    d --> pr["ProviderRegistry<br/>getProvider · getEndpoint"]
    d --> mr["ModelRegistry<br/>getModel · getModelName"]
```

Pistachio calls the Diamond address for everything. The Diamond routes
each call to the correct facet automatically.

File: `src/contracts/diamond/` (read-only calls), `src/contracts/signing/` (write calls)

## What is Multicall3?

**Multicall3** is a utility smart contract deployed at a well-known address
on every EVM chain (`0xcA11bde05977b3631167028862bE2a173976CA11`). It lets
you batch multiple contract calls into a single transaction.

```
Without Multicall3:          With Multicall3:
tx1: openSession(modelA)     tx1: multicall.aggregate3([
tx2: openSession(modelB)           openSession(modelA),
tx3: openSession(modelC)           openSession(modelB),
                                   openSession(modelC),
3 txs, 3 nonces, ~9s              ])
                              1 tx, 1 nonce, ~3s
```

### The msg.sender Problem

When Multicall3 calls `openSession`, the Diamond sees `msg.sender = Multicall3`
(not the user's wallet). If the SessionRouter validates that the caller
matches the approval signer, the call reverts because the addresses don't match.

**This is why Multicall3 batch staking was removed.** The Multicall3 tx
succeeded (status=1) because `allowFailure: true` was set on each inner call.
But every inner `openSession` reverted because msg.sender was wrong: the
receipt had 0 logs and 0 events, so no sessions were created. Pistachio now
sends concurrent individual transactions instead (see below).

```
User wallet: 0x8b54...6860
Multicall3:  0xcA11...CA11

openSession checks: require(msg.sender == approval.user)
  msg.sender = 0xcA11...CA11 (Multicall3, not the user)
  approval.user = 0x8b54...6860 (the user)
  → REVERT (silently swallowed by allowFailure)
```

File: `src/contracts/multicall.rs` (kept as a documented postmortem; the executable Multicall3 batch-open code has been removed)

### Correct Approach: Concurrent Individual Transactions

Instead of Multicall3, send N individual `openSession` transactions
concurrently. CachedNonceManager assigns nonces N through N+48. All txs
hit the mempool at once and mine in 1-2 blocks (~4-6 seconds).

```mermaid
flowchart LR
    s["Send concurrently<br/>(within ~100ms)"]
    s --> t1["tx1: nonce=502<br/>openSession(modelA)"]
    s --> t2["tx2: nonce=503<br/>openSession(modelB)"]
    s --> t3["tx3: nonce=504<br/>openSession(modelC)"]
    t1 --> b["mined in block 12345 (~2s later)"]
    t2 --> b
    t3 --> b
```

This is nearly as fast as Multicall3 but preserves msg.sender.

## The openSession Flow

```
1. Find bid in marketplace cache
   → bid has: provider address, model ID, price per second

2. TCP to provider (MOR RPC protocol):
   → Send session.request with: user, pubkey, spend, timestamp, bidId
   → Provider returns: approval bytes + approval signature
   → These authorize the provider to accept sessions from this user

3. On-chain transaction:
   → Call SessionRouter.openSession(user, stake, isDirectPay, approval, sig)
   → Contract validates approval signature (provider signed it)
   → Contract locks the staked MOR
   → Contract emits SessionOpened(user, sessionId, provider)
   → Receipt contains the sessionId in event logs

4. Local pool update:
   → Add session to local pool with the on-chain sessionId
   → Update lane manager so inference can use it immediately
   → Set provider endpoint for the session's provider
```

File: `src/routes/sessions/create.rs` (single session flow); on-chain open in `src/contracts/open.rs` (`open_session_with_approval`)

## The closeSession Flow

```
1. Request provider report (optional, 15s timeout):
   → TCP to provider: session.report with sessionId
   → Provider returns signed receipt (proves session was used)
   → If provider doesn't respond: proceed without it (dispute close)

2. On-chain transaction:
   → Call SessionRouter.closeSession(sessionId, report)
   → With provider report: closeoutType=0 (normal, MOR returns immediately)
   → Without provider report: closeoutType=1 (dispute, MOR locked 24 hours)

3. Local cleanup:
   → Remove session from pool
   → Invalidate chain session cache
```

File: `src/operations/close.rs` (single session close)
File: `src/operations/reclaim.rs` (batch close for expired sessions)
