# Provider Behavior

Status: verified behavior and active caveats from live provider testing.

## Connection Model

Pistachio's active MOR RPC path opens a fresh TCP connection for each message, writes JSON plus a newline, flushes, shuts down the write side, then reads until the response is valid JSON or the timeout fires.

This is the behavior implemented in `src/morrpc/persistent.rs`.

## Session Initialization

`session.request` establishes provider-side state for a staked session. Pistachio currently serializes init calls with a global provider-client mutex because concurrent `session.request` bursts have caused provider hangs.

## Per-Session Concurrency

One session is one inference lane. Pistachio uses a per-session semaphore so only one prompt uses a given session at a time. For concurrent inference, open multiple sessions.

## Streaming

Streaming MOR RPC remains unreliable. Pistachio uses non-streaming provider responses and can simulate streaming to clients by chunking the final response. Track this under [../../known-issues/resolved/002-tcp-streaming-broken.md](../../known-issues/resolved/002-tcp-streaming-broken.md).

## Blocked Providers

Some endpoints accept `session.request` but do not answer `session.prompt`. Pistachio keeps a hardcoded blocklist in `src/provider/types.rs` (`is_provider_blocked`) and also uses a circuit breaker for repeated provider failures.

## Historical Notes

Older docs disagreed about same-connection vs separate-connection behavior, newline framing, and write shutdown. Treat [mor-rpc.md](mor-rpc.md) and the current code path as canonical. Resolved investigations are recorded under [../../known-issues/resolved/](../../known-issues/resolved/).
