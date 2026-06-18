# Roadmap & Known Limitations

Planned work and limitations worth flagging. **Nothing here is shipped** - see
[../architecture/](../architecture/) and [../product/](../product/) for as-built
behavior. Items move out of this doc when they land.

## Planned (not built)

### Per-token TCP streaming

The low-level pieces exist (`src/morrpc/tcp/stream.rs::send_streaming`,
`src/provider/prompt/streaming.rs::initiate_and_prompt_streaming`), but they are
**not wired into the HTTP path** - `initiate_and_prompt_streaming` has no call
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

- Post-stake session probing: probe a freshly-opened session before routing real
  traffic, so the first request doesn't eat a timeout against a dead provider.
- Provider health scoring fed into the auto-staker to prefer healthier providers.

## Known limitations (network / protocol level)

These are properties of the Morpheus network and providers. Full operational
detail lives in [../security/gotchas.md](../security/gotchas.md).

- **Output-token ceilings are provider-specific** (~920 on the main public
  provider) and undiscoverable before staking.
- **Large prompts rejected as "invalid signature"** above ~1K-token effective
  context, observed with provider.mor.org specifically. Other providers handled
  large prompts fine, so it is provider-specific, not a universal protocol bug;
  root cause not confirmed.
- **Close requires a provider-signed report**, or MOR locks ~24h.
- **Observed stake drift on close** (once, ~0.3%), not confirmed as an inherent
  protocol fee and likely config/provider-specific. Give any unattended
  auto-staker a minimum-balance guard regardless.
- **Provider errors are unstructured** and there is no protocol version field.
