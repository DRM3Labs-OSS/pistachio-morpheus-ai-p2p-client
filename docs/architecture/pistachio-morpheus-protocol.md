# Pistachio + Morpheus Protocol

How Pistachio connects to the Morpheus network. From bid discovery to AI inference, direct to contracts on Base.

> This is the full technical reference with implementation details. A plaintext
> agent-facing summary is served at `/llms.txt` and `/llms-full.txt`.

---

## Pistachio Overview

### 1. Marketplace Discovery

Pistachio reads available providers and their model bids directly from Base-chain contracts via RPC. No intermediary, no proxy, no off-chain index.

```mermaid
flowchart LR
    subgraph Base["Base L2 (Diamond Contract 0x6aBE)"]
      PR["ProviderRegistry<br/>getActiveProviders()"]
      MK["Marketplace<br/>getProviderActiveBids()"]
      MR["ModelRegistry<br/>getModel(bytes32)"]
    end
    P["Pistachio<br/>(your machine)"] -->|"RPC call (16 concurrent)"| PR
    P -->|"RPC call"| MK
    P -->|"per unique model ID"| MR
    PR --> EP["Provider Endpoints<br/>IP:port per provider"]
    MK --> BD["Active Bids<br/>bidId, modelId, price"]
    MR --> MN["Model Names<br/>human-readable"]
    EP & BD & MN --> C["Local Cache<br/>refreshed every 5 min"]
```

- Providers register on-chain with their TCP endpoint (IP:port)
- Each provider publishes bids: one bid per model they serve, with a pricePerSecond
- Pistachio fetches all of this at boot, caches locally, refreshes in background
- Dead or blocked providers are filtered out before any staking decision

### 7. Full Lifecycle (Timing)

End to end, from discovery to MOR return.

```mermaid
flowchart TB
    subgraph D["1. Discovery (~5s, cached)"]
      D1["getActiveProviders()"] --> D2["getProviderActiveBids()"]
      D2 --> D3["Cache bids locally"]
    end
    subgraph S["2. Batch Stake (~8s for 20 models)"]
      S1["TCP: session.request x20"] --> S2["On-chain: openSession x20"]
      S2 --> S3["30s cooldown<br/>(provider sync)"]
    end
    subgraph I["3. Parallel Inference (~1-30s)"]
      I1["Claim lanes"] --> I2["TCP: session.prompt x20<br/>(all in parallel)"]
      I2 --> I3["AI responses"] --> I4["Release lanes"]
    end
    subgraph C["4. Close (~6s for 20 sessions)"]
      C1["TCP: session.report x20<br/>(get provider receipts)"] --> C2["On-chain: closeSession x20"]
      C2 --> C3["MOR returned<br/>(all 100 MOR back)"]
    end
    D --> S --> I --> C
```

- Total wall time: ~50-75s for 20 models (dominated by the 30s cooldown)
- Batch staking: all approvals + transactions fire concurrently (~8s for 20)
- Parallel inference: all models prompted simultaneously
- Provider-signed close: MOR returns in the same block as the close tx

---

## Protocol Deep Dive

### 2. Provider Approval (TCP Handshake)

Before you can stake, the provider must approve your session. This happens over a raw TCP connection using the MOR RPC protocol.

```mermaid
sequenceDiagram
    participant C as Consumer (Pistachio)
    participant P as Provider (proxy-router)
    Note over C: Found bid for "glm-5" from provider 0x5a42...
    Note over C: Resolved endpoint: 104.238.164.108:3333

    rect rgb(26, 46, 26)
    Note over C,P: TCP Connection 1: session.request
    C->>P: Connect to 104.238.164.108:3333
    C->>P: {"method": "session.request",<br/>"params": {"bidId": "0xabc...",<br/>"stake": "5000000000000000000"}}
    P-->>P: Verify bid exists, check capacity
    P-->>P: Generate ephemeral keypair
    P-->>C: {"approval": "0x...",<br/>"approvalSig": "0x...",<br/>"providerPubKey": "0x..."}
    Note over C,P: TCP connection closed
    end

    Note over C: Now have provider's cryptographic approval
    Note over C: approval bytes + signature = proof provider agreed
```

- session.request is a JSON-RPC call over raw TCP (not HTTP)
- Provider checks: is the bid valid? do I have capacity? is the stake enough?
- Provider returns a signed approval that Pistachio submits on-chain
- The approval has a short TTL. If you wait too long, it expires (error 0x69edda4d)
- Batch staking: approvals collected concurrently, throttled to avoid overwhelming the provider

### Provider Capacity Gate

Before the provider issues an approval, it checks whether it has capacity to serve another session. This is entirely provider-side logic -- the consumer only sees the result.

```mermaid
sequenceDiagram
    participant C as Consumer (Pistachio)
    participant P as Provider (proxy-router)
    participant MC as ModelConfigLoader
    participant CM as CapacityManager
    participant SS as SessionStorage

    rect rgb(26, 46, 26)
    Note over C,P: TCP: session.request (from step 2)
    C->>P: {"method": "session.request",<br/>"params": {"bidId": "0xabc..."}}
    end

    rect rgb(38, 38, 26)
    Note over P,SS: Provider-internal capacity check
    P->>MC: ModelConfigFromID(modelID)
    MC-->>P: ModelConfig {ConcurrentSlots, CapacityPolicy}
    P->>CM: CreateCapacityManager(modelConfig, storage)
    Note over CM: Factory: "simple" or "idle_timeout"<br/>(default: "simple")

    alt CapacityPolicy = "simple"
        CM->>SS: GetSessionsForModel(modelID)
        SS-->>CM: [sessionId, sessionId, ...]
        CM->>CM: Count sessions where<br/>EndsAt > now
        Note over CM: active < ConcurrentSlots?
    else CapacityPolicy = "idle_timeout"
        CM->>SS: GetActivities(modelID)
        SS-->>CM: [{SessionID, EndTime}, ...]
        CM->>CM: Count sessions where<br/>EndsAt > now AND<br/>EndTime > now - 15min
        Note over CM: active < ConcurrentSlots?
    end

    CM-->>P: HasCapacity: true/false
    end

    alt No capacity
        P-->>C: error: "no capacity"
        Note over C: Must try a different provider or retry later
    else Has capacity
        P-->>P: Generate ephemeral keypair
        P-->>C: {"approval": "0x...",<br/>"approvalSig": "0x..."}
        Note over C: Proceed to on-chain staking (step 3)
    end
```

> **Source:** `capacity_manager.go:29-55` (SimpleCapacityManager), `capacity_manager.go:72-110` (IdleTimeoutCapacityManager), `capacity_manager.go:112-121` (CreateCapacityManager factory), `proxy_receiver.go:418-426` (capacity check in SessionRequest handler), `models_config.go:42-50` (ModelConfig struct).

**What the consumer sees vs what it does not:**

| | Detail |
|---|--------|
| **SEES** | `"Provider at capacity"` or `"no capacity"` error string (both observed in the wild) |
| **DOES NOT SEE** | ConcurrentSlots value |
| **DOES NOT SEE** | Current occupancy count |
| **DOES NOT SEE** | CapacityPolicy type (`simple` vs `idle_timeout`) |
| **DOES NOT SEE** | Retry timing -- no backoff hint, no queue position |

- ConcurrentSlots=0 means unlimited (no capacity enforcement)
- The `idle_timeout` policy is more forgiving: sessions idle for 15+ minutes don't count toward the limit
- The `idle_timeout` policy also garbage-collects activity records older than 60 minutes
- From the consumer's perspective, a capacity rejection looks identical to any other provider refusal -- retry with a different provider

### 3. Stake on Diamond (On-Chain)

With the provider's approval in hand, Pistachio submits an openSession transaction to the Diamond contract. MOR gets locked, session gets created.

```mermaid
sequenceDiagram
    participant C as Consumer (Pistachio)
    participant D as Diamond (SessionRouter)
    participant MOR as MOR Token

    rect rgb(26, 46, 26)
    Note over C,D: On-chain transaction
    C->>D: openSession(<br/>stake: 5 MOR,<br/>approval: 0x...,<br/>approvalSig: 0x...,<br/>isDirectPayment: false)
    D-->>D: Verify msg.sender == approval.user
    D-->>D: Verify provider signature
    D-->>MOR: transferFrom(user, contract, 5 MOR)
    MOR-->>D: MOR locked in contract
    D-->>D: Create session struct
    D-->>D: Emit SessionOpened(sessionId, ...)
    D-->>C: Transaction receipt with logs
    end

    C-->>C: Parse sessionId from event logs
    C-->>C: Store session + provider endpoint locally
    C-->>C: Available for inference after 30s cooldown

    Note over C: Session is live. MOR is locked but returns on close.
```

- Diamond contract (EIP-2535): all facets share one address 0x6aBE1d...
- Validation: msg.sender must match the user in the approval (on-chain check)
- isDirectPayment=false: full stake returns on close (no MOR consumed)
- 5 MOR stake = ~10 min session. 100 MOR = ~3.8 hours. MOR always comes back.
- Batch mode: N models stake concurrently in one operation

### 4. Session Cooldown (30 seconds)

The provider needs time to see the new session on-chain. Pistachio waits 30 seconds before routing any inference through it.

```mermaid
flowchart LR
    S["Session Created<br/>(source: Local)"] --> CD{"30s Cooldown<br/>is_synced() = false"}
    CD -->|"Time elapsed"| A["Available<br/>is_synced() = true"]
    CD -->|"Still waiting"| W["Filtered from<br/>get_available()"]
    W -.-> CD
    A --> LM["Lane Manager<br/>update_from_pool()"]
    LM --> R["Ready<br/>1 lane per session"]
```

- Base L2 blocks are ~2 seconds, but provider sync can take longer
- During cooldown, session exists in pool but is excluded from inference selection
- If ALL sessions are in cooldown, chat returns 'sessions_in_cooldown' with countdown
- Lane Manager maps: model_id -> available session count

### 5. Inference: The Provider Dance

Each inference request opens a new TCP connection. The consumer (Pistachio) and provider exchange session keys, then the prompt flows to the AI backend.

```mermaid
sequenceDiagram
    participant U as User
    participant C as Pistachio
    participant LM as Lane Manager
    participant MK as Marketplace Cache
    participant P as Provider (proxy-router)
    participant AI as LLM Backend (LiteLLM)

    U->>C: POST /inference/v1/chat/completions<br/>{"model": "glm-5", "messages": [...]}

    rect rgb(26, 46, 26)
    Note over C,LM: Lane claim (atomic, under write lock)
    C->>LM: claim("0x7f2a..." model_id)
    LM-->>LM: Find session not in_use, not expired
    LM-->>LM: Mark session.in_use = true
    LM-->>C: Lane claimed (session 0x31b6...)
    end

    rect rgb(46, 38, 26)
    Note over C,MK: Endpoint bridge (v0.19.6)
    C->>C: get_endpoint(session.provider)?
    alt Chain address not in endpoint map
        C->>MK: Look up bid_id in marketplace
        MK-->>C: Found provider endpoint via bid
        C->>C: set_endpoint(chain_addr, endpoint)
        Note over C: Bridged: delegation address → marketplace endpoint
    end
    end

    rect rgb(38, 38, 26)
    Note over C,P: TCP Connection 2: session.prompt
    C->>P: Connect to provider.mor.org:3333
    C->>P: {"method": "session.prompt",<br/>"params": {<br/>"sessionId": "0x31b6...",<br/>"timestamp": 1778041953676,<br/>"message": {"model":"glm-5",<br/>"messages":[...]}<br/>}}
    P-->>P: Verify session exists on-chain

    rect rgb(46, 38, 26)
    Note over P: Per-session semaphore gate
    P-->>P: sessionSema.Acquire(sessionID)<br/>semaphore.NewWeighted(1) per session
    Note over P: If another request is in-flight<br/>on this session: BLOCKS here<br/>until first request completes
    end

    P->>AI: POST /v1/chat/completions<br/>Forward to LiteLLM backend
    AI-->>P: {"choices":[{"message":{"content":"..."}}]}
    P-->>P: sessionSema.Release(sessionID)
    P-->>C: Response JSON (may be ECIES encrypted)
    Note over C,P: TCP connection closed
    end

    C-->>C: Parse response, extract tokens
    C->>LM: release lane (session.in_use = false)
    C-->>U: {"choices":[...], "usage":{...}}

    Note over C: Session auto-released on timeout or error
```

- Each prompt opens a NEW TCP connection (not persistent)
- Timestamps are in MILLISECONDS (not seconds)
- 1 session = 1 concurrent request. Provider enforces this with a per-session semaphore (`semaphore.NewWeighted(1)` per session, `session_semaphore.go:49-51`). A second request on the same session blocks until the first completes or the context is cancelled (`controller_morrpc.go:176-183`). The semaphore is acquired before the prompt handler and released via `defer` after it returns.
- Failover: up to 5 different sessions tried on failure
- 120s read timeout on the prompt round-trip prevents dead providers from hanging forever (`src/morrpc/tcp/send.rs`)
- **Endpoint bridge (v0.19.6):** If the session's on-chain provider address differs from the marketplace address (provider delegation), the bridge resolves the endpoint via bid_id lookup and caches it. Fires once per address.

### 6. Provider-Signed Close

When you close a session, the provider signs a receipt proving it was used. This receipt tells the Diamond contract to return your MOR immediately. Without it, your MOR is locked for 24 hours.

```mermaid
sequenceDiagram
    participant C as Pistachio
    participant P as Provider (proxy-router)
    participant D as Diamond (SessionRouter)
    participant MOR as MOR Token

    Note over C: Session expired or user requested close
    C-->>C: Look up stored provider_endpoint<br/>(saved at stake time, not from chain)

    rect rgb(26, 46, 26)
    Note over C,P: TCP Connection 3: session.report
    C->>P: Connect to stored endpoint
    C->>P: {"method": "session.report",<br/>"params": {"sessionId": "0x31b6..."}}
    P-->>P: Look up session usage
    P-->>P: Sign receipt with provider key
    P-->>C: {"message": "0x...",<br/>"signature": "0x..."}
    Note over C,P: TCP connection closed
    end

    rect rgb(26, 46, 26)
    Note over C,D: On-chain close
    C->>D: closeSession(sessionId,<br/>providerReport: [message, sig])
    D-->>D: Verify provider signature
    D-->>D: closeoutType = 0 (normal close)
    D->>MOR: transfer(user, 5 MOR)
    MOR-->>C: MOR returned immediately
    end

    Note over C: Session removed from pool, nonce state clean

    rect rgb(46, 26, 26)
    Note over C,D: WITHOUT provider report (dispute close)
    C->>D: closeSession(sessionId, empty report)
    D-->>D: closeoutType = 1 (dispute)
    D-->>D: MOR locked for 24 hours
    Note over D: User must wait 24h, then withdraw
    end
```

- Provider endpoint is stored locally at stake time, used directly for the close handshake.
- pricePerSecond=0 on all current providers: full stake returns regardless of session duration
- closeoutType=0 (provider-signed): MOR returns in the same block
- closeoutType=1 (dispute): MOR locked 24 hours in contract. Triggered when provider report is missing.
- The only real cost of running Pistachio is ETH gas: ~$0.001 per open + close

---

Pistachio. Direct to contracts, no proxy.
