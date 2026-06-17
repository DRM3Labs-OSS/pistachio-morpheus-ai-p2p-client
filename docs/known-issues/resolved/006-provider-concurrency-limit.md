# 006: Morpheus Provider TCP Concurrency Limit

**Status:** RESOLVED (provider-side, not fixable by Pistachio)
**Discovered:** 2026-05-05 during canary test runs
**Affects:** Network Canary, any scenario with 6+ simultaneous inference requests to the same provider

## Symptom

When running canary tests with many models (20+), the first ~10 models succeed, then all subsequent models fail with "Request timed out after 90000ms" and zero trace data. All failures share the same overlap count (typically 6), indicating they were all in-flight simultaneously.

## Root Cause

Morpheus providers (observed on `provider.mor.org:3333`) have a TCP connection concurrency limit. The MOR RPC protocol uses a new TCP connection per inference request (`session.prompt`). When 6+ TCP connections arrive simultaneously:

1. The provider accepts the first few connections
2. Excess connections are silently queued or dropped (no RST, no error)
3. The TCP connect call on our side blocks indefinitely
4. The 90s client-side timeout fires
5. No response bytes are ever received, so no trace data is captured

This is not a Pistachio bug. The provider imposes the limit. We cannot change provider behavior.

## Why the First Models Succeed

Sessions are staked sequentially (one at a time, ~2-8s each). Each model's cooldown starts when its stake confirms. The first models to finish cooldown test one-by-one because their cooldowns expire at different times. As more models finish staking, their cooldowns cluster together, and they all try to test at the same time.

Example timeline (10 models, 30s cooldown):
```
Model 1: staked at t=0,  cooldown done at t=30  → tests alone → OK
Model 2: staked at t=8,  cooldown done at t=38  → tests alone → OK
Model 3: staked at t=10, cooldown done at t=40  → overlaps with 2 → OK
...
Model 8: staked at t=14, cooldown done at t=44  → overlaps with 5 others → TIMEOUT
Model 9: staked at t=16, cooldown done at t=46  → overlaps with 6 others → TIMEOUT
```

## Mitigation (Implemented)

### 1. Serialized Inference (canary test)

Inference requests run one at a time with a 2s gap between models.
Previously used `Promise.all` (parallel) with stagger/jitter, but
bursts still occurred with 20+ models. Serialization keeps the
provider at 1 concurrent request regardless of model count.

See `docs/architecture/provider-concurrency.md` for the full analysis
of the proxy-router source (TCP server, session semaphore, AI backend
bottleneck).

### 2. Retry on Timeout

Timeout errors (catch block) are now retryable. The canary tries up to 3 times with increasing cooldowns (30s, 45s, 60s). Previously, a timeout in the catch block broke out of the retry loop immediately (showed 1/3 on all failures).

### 3. Trace Data on Failure

The catch block now calls `addTrace()` so timeout failures produce visible trace data instead of "No trace data captured."

## What Would Fix This Permanently

- **Provider-side:** Increase the TCP connection limit or implement request queuing
- **Pistachio-side (future):** Per-provider concurrency semaphore in the inference handler. Limit to N concurrent TCP connections per provider address (e.g., 3). Queue excess requests and dispatch them as connections free up. This would make the stagger unnecessary.
- **Protocol-side (future):** HTTP/2 multiplexing instead of one-TCP-per-request. The MOR RPC protocol currently mandates a fresh TCP connection per `session.prompt`. Connection reuse would eliminate the concurrency problem entirely.

## Diagnostics

To confirm this issue is happening:

1. Check canary results: all failures will have the same high overlap count
2. Check pistachio logs: no `session.prompt` or `TCP connected` entries for the failing models (the connection never established)
3. Check logs for `get_endpoint → None` warnings (separate issue, different provider)
4. Compare successful models' stake times vs failed models' stake times: failures cluster around the same cooldown-done window
