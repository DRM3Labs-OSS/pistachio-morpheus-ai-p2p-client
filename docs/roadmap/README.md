# Roadmap & Known Limitations

Planned work and limitations worth flagging. **Nothing here is shipped** — see
[../architecture/](../architecture/) and [../product/](../product/) for as-built
behavior. Items move out of this doc when they land.

## Planned (not built)

### Per-token TCP streaming

The low-level pieces exist (`src/morrpc/tcp/stream.rs::send_streaming`,
`src/provider/prompt/streaming.rs::initiate_and_prompt_streaming`), but they are
**not wired into the HTTP path** — `initiate_and_prompt_streaming` has no call
site. The SSE path (`src/inference/stream/mod.rs`) reads the full response with
the non-streaming `initiate_and_prompt` and emits simulated chunks. Wiring real
per-token streaming would let the read deadline reset on first token, fixing the
120s-total-response timeout that degrades long outputs. Remaining work is roughly
wiring the SSE generator to the streaming reader plus testing against a
streaming-capable provider.

### Hashed gateway-key storage

Gateway keys are currently stored in plaintext in SQLite and the admin API can
return full keys. The intended design is hashed storage plus one-time key reveal.

### Provider-capacity awareness

Sessions are a payment construct, not a capacity guarantee, and a provider's real
concurrent capacity and output ceiling are not discoverable before staking.
Planned mitigations: track in-flight prompts per provider, learn observed capacity
adaptively, return 429 immediately at observed capacity (instead of hanging to the
read timeout), and avoid retrying to the same provider on a capacity timeout.

### Session-source unification

Two parallel chain-derived session views exist (the session pool and an enriched
chain cache). Long-term these should collapse into one source serving both
inference routing and UI. Not started.

### Smaller planned items

- A safe default `max_tokens` cap (e.g. 500) when the caller omits one, instead of
  relying on opaque provider/backend defaults.
- Post-stake session probing: probe a freshly-opened session before routing real
  traffic, so the first request doesn't eat a timeout against a dead provider.
- Provider health scoring fed into the auto-staker to prefer healthier providers.

## Known limitations (network / protocol, may never be ours to fix)

These are properties of the Morpheus network and providers. Full operational
detail lives in [../security/gotchas.md](../security/gotchas.md).

- **Output-token ceilings are provider-specific** (~920 on the main public
  provider) and undiscoverable before staking.
- **Large prompts fail "invalid signature"** (~1K-token effective context) due to
  a Go proxy-router JSON re-serialization bug — no client-side fix preserves full
  context.
- **Close requires a provider-signed report**, or MOR locks ~24h.
- **A small protocol fee (~0.3%) is taken on every close**, so an unattended
  auto-staker slowly drains the wallet.
- **Provider errors are unstructured** and there is no protocol version field.

## Proposals to the Morpheus project

DRM3 has separately drafted protocol-improvement proposals to the Morpheus
project (contract deployment transparency, a formal MOR-RPC spec + test vectors, a
provider response contract, provider quality/accountability, provider capability
advertisement, and a protocol-level `max_tokens` default). Those are advocacy to
upstream, not Pistachio features, and are not tracked here.
