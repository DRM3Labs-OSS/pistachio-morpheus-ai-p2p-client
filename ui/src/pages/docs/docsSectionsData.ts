import type { Section } from "./docsSections";

// Overview group — what Pistachio is and how it fits together.
export const overviewSections: Section[] = [
  {
    group: "overview",
    title: "1. Marketplace Discovery",
    description:
      "Pistachio reads available providers and their model bids directly from Base-chain contracts via RPC. No intermediary, no proxy, no central router.",
    chart: `flowchart LR
    subgraph Base["Base L2 (Diamond Contract 0x6aBE)"]
      PR["ProviderRegistry\ngetActiveProviders()"]
      MK["Marketplace\ngetProviderActiveBids()"]
      MR["ModelRegistry\ngetModel(bytes32)"]
    end
    P["Pistachio\n(your machine)"] -->|"RPC call (16 concurrent)"| PR
    P -->|"RPC call"| MK
    P -->|"per unique model ID"| MR
    PR --> EP["Provider Endpoints\nIP:port per provider"]
    MK --> BD["Active Bids\nbidId, modelId, price"]
    MR --> MN["Model Names\nhuman-readable"]
    EP & BD & MN --> C["Local Cache\nrefreshed every 5 min"]`,
    details: [
      "Providers register on-chain with their TCP endpoint (IP:port)",
      "Each provider publishes bids: one bid per model they serve, with a pricePerSecond",
      "Pistachio fetches all of this at boot, caches locally, refreshes in background",
      "Dead or blocked providers are filtered out before any staking decision",
    ],
  },
  {
    group: "overview",
    title: "7. Full Lifecycle (Timing)",
    description: "End to end, from discovery to MOR return.",
    chart: `flowchart TB
    subgraph D["1. Discovery (~5s, cached)"]
      D1["getActiveProviders()"] --> D2["getProviderActiveBids()"]
      D2 --> D3["Cache bids locally"]
    end
    subgraph S["2. Batch Stake (~8s for 20 models)"]
      S1["TCP: session.request x20"] --> S2["On-chain: openSession x20"]
      S2 --> S3["30s cooldown\n(provider sync)"]
    end
    subgraph I["3. Parallel Inference (~1-30s)"]
      I1["Claim lanes"] --> I2["TCP: session.prompt x20\n(all in parallel)"]
      I2 --> I3["AI responses"] --> I4["Release lanes"]
    end
    subgraph C["4. Close (~6s for 20 sessions)"]
      C1["TCP: session.report x20\n(get provider receipts)"] --> C2["On-chain: closeSession x20"]
      C2 --> C3["MOR returned\n(all 100 MOR back)"]
    end
    D --> S --> I --> C

    style D1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style D2 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style D3 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style S1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style S2 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style S3 fill:#2a2a1a,stroke:#eab308,color:#e7e5e4
    style I1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style I2 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style I3 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style I4 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style C1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style C2 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style C3 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4`,
    details: [
      "Total wall time: ~50-75s for 20 models (dominated by the 30s cooldown)",
      "Batch staking: all approvals + transactions fire concurrently (~8s for 20)",
      "Parallel inference: all models prompted simultaneously",
      "Provider-signed close: MOR returns in the same block as the close tx",
    ],
  },
];

// Protocol group — the TCP handshakes and on-chain transactions.
export const protocolSections: Section[] = [
  {
    group: "protocol",
    title: "2. Provider Approval (TCP Handshake)",
    description:
      "Before you can stake, the provider must approve your session. This happens over a raw TCP connection using the MOR RPC protocol.",
    chart: `sequenceDiagram
    participant C as Consumer (Pistachio)
    participant P as Provider (proxy-router)
    Note over C: Found bid for "glm-5" from provider 0x5a42...
    Note over C: Resolved endpoint: 104.238.164.108:3333

    rect rgb(26, 46, 26)
    Note over C,P: TCP Connection 1: session.request
    C->>P: Connect to 104.238.164.108:3333
    C->>P: {"method": "session.request",<br>"params": {"bidId": "0xabc...",<br>"stake": "5000000000000000000"}}
    P-->>P: Verify bid exists, check capacity
    P-->>P: Generate ephemeral keypair
    P-->>C: {"approval": "0x...",<br>"approvalSig": "0x...",<br>"providerPubKey": "0x..."}
    Note over C,P: TCP connection closed
    end

    Note over C: Now have provider's cryptographic approval
    Note over C: approval bytes + signature = proof provider agreed`,
    details: [
      "Provider checks: is the bid valid? do I have capacity? is the stake enough?",
      "Provider returns a signed approval that Pistachio submits on-chain",
      "The approval has a short TTL. If you wait too long, it expires and must be re-requested",
      "Batch staking: approvals collected concurrently, throttled to avoid overwhelming the provider",
    ],
  },
  {
    group: "protocol",
    title: "3. Stake on Diamond (On-Chain)",
    description:
      "With the provider's approval in hand, Pistachio submits an openSession transaction to the Diamond contract. MOR gets locked, session gets created.",
    chart: `sequenceDiagram
    participant C as Consumer (Pistachio)
    participant D as Diamond (SessionRouter)
    participant MOR as MOR Token

    rect rgb(26, 46, 26)
    Note over C,D: On-chain transaction
    C->>D: openSession(<br>stake: 5 MOR,<br>approval: 0x...,<br>approvalSig: 0x...,<br>isDirectPayment: false)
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

    Note over C: Session is live. MOR is locked but returns on close.`,
    details: [
      "Your full MOR stake returns on close. No MOR is consumed for compute.",
      "5 MOR stake = ~10 min session. 100 MOR = ~3.8 hours. MOR always comes back.",
      "Batch mode: N models stake concurrently in one operation",
    ],
  },
  {
    group: "protocol",
    title: "4. Session Cooldown (30 seconds)",
    description:
      "The provider needs time to see the new session on-chain. Pistachio waits 30 seconds before routing any inference through it.",
    chart: `flowchart LR
    S["New Session"] --> CD{"30s Cooldown\nSyncing"}
    CD -->|"Time elapsed"| A["Available\nSynced"]
    CD -->|"Still waiting"| W["Excluded from\ninference queue"]
    W -.-> CD
    A --> R["Ready\n1 lane per session"]`,
    details: [
      "Base L2 blocks are ~2 seconds, but provider sync can take longer",
      "During cooldown, session exists but is excluded from inference selection",
      "If all sessions are in cooldown, chat waits for cooldown to complete",
    ],
  },
  {
    group: "protocol",
    title: "5. Inference: The Provider Dance",
    description:
      "Each inference request opens a new TCP connection. The consumer (Pistachio) and provider exchange session keys, then the prompt flows to the AI backend.",
    chart: `sequenceDiagram
    participant U as User
    participant C as Pistachio
    participant LM as Lane Manager
    participant P as Provider (proxy-router)
    participant AI as LLM Backend (LiteLLM)

    U->>C: POST /v1/chat/completions<br>{"model": "glm-5", "messages": [...]}

    rect rgb(26, 46, 26)
    Note over C,LM: Claim a session lane
    C->>LM: claim(model_id)
    LM-->>LM: Find available session
    LM-->>LM: Reserve lane
    LM-->>C: Lane claimed
    end

    rect rgb(38, 38, 26)
    Note over C,P: TCP Connection 2: session.prompt
    C->>P: Connect to 104.238.164.108:3333
    C->>P: {"method": "session.prompt",<br>"params": {<br>"sessionId": "0x31b6...",<br>"timestamp": 1778041953676,<br>"message": {"model":"glm-5",<br>"messages":[...]}<br>}}
    P-->>P: Verify session exists on-chain
    P-->>P: Check per-session semaphore (1 concurrent)
    P->>AI: POST /v1/chat/completions<br>Forward to LiteLLM backend
    AI-->>P: {"choices":[{"message":{"content":"..."}}]}
    P-->>C: Response JSON (may be ECIES encrypted)
    Note over C,P: TCP connection closed
    end

    C-->>C: Parse response, extract tokens
    C->>LM: release lane
    C-->>U: {"choices":[...], "usage":{...}}

    Note over C: Session auto-released on timeout or error`,
    details: [
      "1 session = 1 concurrent request",
      "Failover: up to 5 different sessions tried on failure",
      "90s outer timeout prevents dead providers from hanging forever",
    ],
  },
  {
    group: "protocol",
    title: "6. Provider-Signed Close",
    description:
      "When you close a session, the provider signs a receipt proving it was used. This receipt tells the Diamond contract to return your MOR immediately. Without it, your MOR is locked for 24 hours.",
    chart: `sequenceDiagram
    participant C as Pistachio
    participant P as Provider (proxy-router)
    participant D as Diamond (SessionRouter)
    participant MOR as MOR Token

    Note over C: Session expired or user requested close
    C-->>C: Look up stored provider_endpoint<br>(saved at stake time, not from chain)

    rect rgb(26, 46, 26)
    Note over C,P: TCP Connection 3: session.report
    C->>P: Connect to stored endpoint
    C->>P: {"method": "session.report",<br>"params": {"sessionId": "0x31b6..."}}
    P-->>P: Look up session usage
    P-->>P: Sign receipt with provider key
    P-->>C: {"message": "0x...",<br>"signature": "0x..."}
    Note over C,P: TCP connection closed
    end

    rect rgb(26, 46, 26)
    Note over C,D: On-chain close
    C->>D: closeSession(sessionId,<br>providerReport: [message, sig])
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
    end`,
    details: [
      "Provider endpoint is stored locally at stake time, used directly for the close handshake",
      "Provider-signed close: MOR returns immediately",
      "Without provider receipt: MOR locked 24 hours",
      "The only real cost of running Pistachio is ETH gas: ~$0.001 per open + close",
    ],
  },
];

// Operations group — provider limits and operational reality.
export const operationsSections: Section[] = [
  {
    group: "operations",
    title: "8. What a Provider Actually Is",
    description:
      "A Morpheus provider is three layers. The on-chain wallet accepts your MOR. The proxy-router handles TCP. The backend runs the model. Each layer has different limits, and only the on-chain layer is visible to you before staking.",
    chart: `flowchart TB
    subgraph Chain["Layer 1: On-Chain (visible)"]
      W["Provider Wallet\n0xb399..."] --> B["Bids\n1 bid per model\npricePerSecond"]
      B --> CS["ConcurrentSlots\n(set per bid, not exposed to consumers)"]
    end
    subgraph Proxy["Layer 2: Proxy-Router (opaque)"]
      PR["morpheus-lumerin-node\nTCP :3333"]
      PR --> SEM["Per-Session Semaphore\n1 concurrent req per session"]
      PR --> CAP["Capacity Gate\nrejects when slots full"]
      PR --> ECIES["ECIES Encrypt/Decrypt"]
    end
    subgraph Backend["Layer 3: LLM Backend (opaque)"]
      LLM["vLLM / LiteLLM / Venice API"]
      LLM --> GPU["GPU Capacity\nactual throughput limit"]
      LLM --> CFG["Backend Config\nmax_tokens, temperature, etc."]
    end
    Chain --> Proxy --> Backend

    style W fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style B fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style CS fill:#2a2a1a,stroke:#eab308,color:#e7e5e4
    style PR fill:#292524,stroke:#78716c,color:#e7e5e4
    style SEM fill:#292524,stroke:#78716c,color:#e7e5e4
    style CAP fill:#292524,stroke:#78716c,color:#e7e5e4
    style ECIES fill:#292524,stroke:#78716c,color:#e7e5e4
    style LLM fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4
    style GPU fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4
    style CFG fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4`,
    details: [
      "Layer 1 (green): Visible. You can read bids, prices, and provider addresses on-chain.",
      "Layer 2 (gray): Opaque. The proxy-router's capacity slots and session semaphore are not exposed. You discover limits at session.request time.",
      "Layer 3 (red): Opaque. The backend's max_tokens, GPU count, and actual throughput are invisible. You discover limits when responses come back short.",
      "Key insight: staking MOR buys you a billing relationship, not a GPU reservation. The provider accepted your MOR, but their actual serving capacity is unknown until you use it.",
    ],
  },
  {
    group: "operations",
    title: "9. Sessions vs Lanes vs Concurrency",
    description:
      "Staking 20 sessions does NOT mean 20 concurrent inferences. A session is an on-chain MOR lock. A lane is a local mutex. Actual concurrency depends on the provider's backend.",
    chart: `flowchart LR
    subgraph You["What You Control"]
      S1["Session 1\n20 MOR locked"]
      S2["Session 2\n20 MOR locked"]
      S3["Session 3\n20 MOR locked"]
      SN["... Session 20"]
    end
    subgraph Pistachio["What Pistachio Does"]
      L1["Lane 1\nmutex: idle/in-use"]
      L2["Lane 2\nmutex: idle/in-use"]
      L3["Lane 3\nmutex: idle/in-use"]
      LN["... Lane 20"]
    end
    subgraph Provider["What the Provider Has"]
      GPU1["GPU Slot 1\nactually running"]
      GPU2["GPU Slot 2\nmaybe running"]
      Q["Queue\nwaiting"]
    end
    S1 --> L1 --> GPU1
    S2 --> L2 --> GPU2
    S3 --> L3 --> Q
    SN --> LN --> Q

    style S1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style S2 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style S3 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style SN fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style L1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style L2 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style L3 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style LN fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style GPU1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style GPU2 fill:#2a2a1a,stroke:#eab308,color:#e7e5e4
    style Q fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4`,
    details: [
      "Session = on-chain MOR lock. Created by openSession(). Your MOR returns on close.",
      "Lane = Pistachio's local mutex. Ensures one request per session at a time. This is correct behavior. The Morpheus protocol enforces 1-concurrent-per-session at the provider.",
      "Concurrency = provider's actual GPU/backend capacity. If the provider has 1 GPU, your 20 lanes queue at the provider level.",
      "More sessions to the SAME provider does NOT increase throughput. It increases your QUEUE DEPTH. For real concurrency, you need sessions across DIFFERENT providers serving the same model.",
    ],
  },
  {
    group: "operations",
    title: "10. Known Provider Token Limits",
    description:
      "Providers set their own max_tokens in their backend config. This is invisible until you send a request. If you request 8192 tokens but the provider caps at 2000, you get ~2000 tokens with finish_reason: stop.",
    chart: `flowchart LR
    subgraph Request["Your Request"]
      R["max_tokens: 8192"]
    end
    subgraph Proxy["Provider Proxy"]
      FW["Forwards as-is\n(no token limit)"]
    end
    subgraph Backend["Provider Backend"]
      CAP["Backend config:\nmax_new_tokens = 2000"]
      GEN["Generates ~1800 tokens\nfinish_reason: stop"]
    end
    subgraph Response["What You Get"]
      OUT["~1800 tokens\nNOT the 8192 you asked for"]
    end
    R --> FW --> CAP --> GEN --> OUT

    style R fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style FW fill:#292524,stroke:#78716c,color:#e7e5e4
    style CAP fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4
    style GEN fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4
    style OUT fill:#2a2a1a,stroke:#eab308,color:#e7e5e4`,
    details: [
      "The Morpheus protocol has no standard for advertising max_tokens per provider.",
      "Each provider configures their own backend limits. These are invisible to consumers.",
      "Observed: provider.mor.org caps at ~1,800 completion tokens regardless of request.",
      "The catalog says 128K context / 8192 max output. That's the MODEL's capability, not what the provider is configured to serve. These are completely different numbers.",
      "There is no field in the Morpheus bid structure for providers to declare their actual configured max_tokens, context limit, or throughput. Consumers discover limits by hitting them.",
      "Workaround: for long-form output, chunk your prompts or use providers known to support higher limits.",
      "Pistachio should track observed token caps per provider (planned for v0.23).",
    ],
  },
  {
    group: "operations",
    title: "11. What Happens Under Load",
    description:
      "Under sustained concurrent load to a single provider, you hit the provider's actual GPU capacity. Requests queue, latency spikes, and eventually time out at 90 seconds.",
    chart: `flowchart TB
    subgraph Low["Low Load (1-2 concurrent)"]
      L1["Request → 1.5s response\n98%+ success"]
    end
    subgraph Med["Medium Load (5 concurrent)"]
      M1["Requests queue at provider\nMedian 23s, P95 142s\n~80% success"]
    end
    subgraph High["High Load (10 concurrent)"]
      H1["Provider saturated\nTimeouts at 90s\nCapacity rejections"]
    end
    Low --> Med --> High

    style L1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style M1 fill:#2a2a1a,stroke:#eab308,color:#e7e5e4
    style H1 fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4`,
    details: [
      "These numbers are from a real 5-minute sustained test against provider.mor.org (2026-05-19).",
      "Low load: 305 RPM, 1.5s median, 98.1% success across 1,527 requests.",
      "Heavy load (8K tokens): 6 RPM, 23s median, provider caps completions at ~1,800 tokens.",
      "The bottleneck is always the provider's backend, not Pistachio or the protocol.",
      "For production throughput: stake across multiple providers, not more sessions to one provider.",
    ],
  },
  {
    group: "operations",
    title: "12. Model Name Resolution",
    description:
      "Models have three identities on the Morpheus network. Mismatches between them are the most common source of 'model not found' errors.",
    chart: `flowchart TB
    subgraph Chain["On-Chain (bytes32 hash)"]
      ID["0x00000000...2a1b324b8f68\n(keccak256 of provider's model string)"]
    end
    subgraph Bid["Provider Bid (free text)"]
      BN["'qwen3-next-80b'\n(provider chose this string)"]
    end
    subgraph Catalog["Pistachio Catalog (display name)"]
      DN["'Qwen 3 Next 80B'\n(our human-friendly name)"]
    end
    subgraph Resolution["Resolution Chain"]
      R1["1. Exact match in name map"] --> R2["2. Try :web / :uncensored suffixes"]
      R2 --> R3["3. Strip suffix, try base name"]
      R3 --> R4["4. Fallback: keccak256 hash"]
    end
    BN -->|"keccak256"| ID
    DN -->|"catalog lookup"| BN
    BN -->|"marketplace sync"| Resolution

    style ID fill:#292524,stroke:#78716c,color:#e7e5e4
    style BN fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style DN fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style R1 fill:#1a2e1a,stroke:#22c55e,color:#e7e5e4
    style R2 fill:#2a2a1a,stroke:#eab308,color:#e7e5e4
    style R3 fill:#2a2a1a,stroke:#eab308,color:#e7e5e4
    style R4 fill:#2e1a1a,stroke:#ef4444,color:#e7e5e4`,
    details: [
      "The on-chain model ID is a keccak256 hash of whatever string the provider used when creating the bid. Different providers can hash different strings for the same model.",
      "Pistachio syncs the name map from marketplace bids at boot and every 5 minutes. If marketplace data is stale or slow, names can't resolve.",
      "If resolution falls through to step 4 (keccak256 fallback), it's a warning. The hash may not match what's on-chain because we're hashing our name, not the provider's.",
      "For operators: if a model shows 'no_session' but you see bids in the marketplace, the name mapping is broken. Check the Activity Log for 'No mapping for...' warnings.",
    ],
  },
];
