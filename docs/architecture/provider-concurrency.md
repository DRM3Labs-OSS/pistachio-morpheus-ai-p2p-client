# Provider Concurrency Model

How Morpheus providers handle concurrent requests, why firing many prompts at
one provider at once causes timeouts, and how Pistachio works around it.

## Provider Architecture (from source)

Source: `Morpheus-Lumerin-Node/proxy-router/`

### TCP Server (`transport/tcp_server.go`)

The provider runs a raw TCP server on port 3333. The accept loop has
**no connection limit** -- every incoming TCP connection is accepted
and dispatched to a goroutine:

```go
// tcp_server.go
for {
    conn, err := listener.Accept()  // accepts everything
    go func() {
        p.handler(ctx, conn)        // one goroutine per connection
    }()
}
```

No `MaxConn`, no semaphore, no backpressure at the TCP layer.

### Per-Session Semaphore (`proxyapi/session_semaphore.go`)

Inside the handler, a `SessionSemaphore` limits to **1 concurrent
request per session** (a weight-1 `semaphore.Weighted` keyed by session ID).

This means: if you send two prompts on the same session, the second
one blocks until the first completes. But prompts on DIFFERENT sessions
can run in parallel -- the semaphore is per-session, not global.

### The Bottleneck: AI Backend

The provider forwards prompts to its AI backend (Venice, local GPU,
etc.). The AI backend has its own concurrency limit. When N concurrent
prompts arrive on N different sessions, the provider accepts all N TCP
connections and forwards all N to the backend. If the backend can only
handle M < N simultaneous requests, the excess queue or timeout at the
backend level -- not at the provider's TCP or semaphore layer.

### Observed Behavior

| Concurrent Requests | Result |
|---|---|
| 1-3 | All succeed, 1-8s response |
| 4-5 | All succeed, some slower (10-20s) |
| 6-10 | First few succeed, rest time out |
| 10+ | Cascade failure |

The threshold varies by provider and time of day. The main provider
(`provider.mor.org`) typically handles ~5 concurrent prompts before
degradation.

## Pistachio Mitigations

### Batch staking is concurrent on-chain txs, not Multicall3

`POST /admin/api/sessions/batch` opens N sessions by firing N individual
`openSession` transactions concurrently (`futures::future::join_all` in
`src/routes/sessions/batch.rs`). Multicall3 is **not** used for writes:
the Diamond contract validates that `msg.sender` matches the approval
signer, which Multicall3 breaks (see `src/contracts/multicall.rs`).

Staking hits the chain, not the provider, so it has no provider-concurrency
issue. The prompt read timeout below is what protects inference.

### Timeout Budget

| Operation | Timeout | Why |
|---|---|---|
| TCP connect | 10s | Initial socket connect to the provider (`src/morrpc/tcp/framing.rs`) |
| `session.request` / `session.prompt` (MOR-RPC read) | 120s | Full provider response read (`src/morrpc/tcp/send.rs`) |
| `session.report` (close report) | 10s | Provider receipt fetch (`src/provider/prompt/report.rs`) |

### Provider Report for Session Close

Sessions are closed with a provider-signed report when possible
(`session.report`). If the provider doesn't respond (common after
timeouts), the session is force-closed with `closeoutType=1` (dispute),
which locks the stake for 24 hours instead of returning it immediately.

## Implications

- **Chat works fine.** A user sends 1 prompt at a time. Even with
  multiple staked models, concurrency at the backend is 1.
- **Staking is blockchain-only.** It hits the chain, not the provider.
  No provider-concurrency issue there.
- **The per-session semaphore is not the bottleneck.** It prevents 2+
  concurrent prompts on the SAME session. The real ceiling is N prompts
  on N DIFFERENT sessions all forwarded to the same AI backend at once.
