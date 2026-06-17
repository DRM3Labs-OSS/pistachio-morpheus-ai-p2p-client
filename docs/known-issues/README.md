# Known Issues

Documented Morpheus protocol, Pistachio SDK, and accounting issues. Active
entries are current product risk; resolved entries are kept only when the
historical lesson still matters.

## Active

| ID | Title | Severity |
|----|-------|----------|
| [KI-001](active/001-dispute-closeout-mor-drain.md) | Dispute closeouts and the MOR hold mechanism | Informational |
| [KI-004](active/004-session-probing-after-stake.md) | No session probing after stake | Medium |
| [KI-005](active/005-provider-report-required-close.md) | Provider-signed report required for session close | Medium |
| [KI-006](active/006-auto-staker-fee-drain.md) | Auto-staker fee drain | Critical |
| [KI-009](active/009-provider-payload-size-limit.md) | Provider signature verification fails on large prompts | High |
| [KI-010](active/010-provider-concurrent-prompt-drop.md) | Provider concurrent prompt capacity is unknown and unguarded | Medium |
| [KI-011](active/011-provider-config-opacity.md) | Provider configuration is opaque | Low |

See also [provider-limitations.md](provider-limitations.md) for a consolidated
summary of observed provider behavior.

## Resolved Or Historical

| ID | Title |
|----|-------|
| [KI-002](resolved/002-tcp-streaming-broken.md) | MOR RPC streaming over TCP is broken |
| [KI-003](resolved/003-expired-sessions-shown-as-staked.md) | Expired sessions displayed as active stakes |
| [KI-004 (TCP affinity)](resolved/004-provider-tcp-session-affinity.md) | Provider key exchange is tied to one TCP connection |
| [KI-006 (concurrency)](resolved/006-provider-concurrency-limit.md) | Morpheus provider TCP concurrency limit |
| [KI-007](resolved/007-inference-silent-fail.md) | Inference silently fails — models time out with no logs |
| [KI-008](resolved/008-dispute-close-lock-leak.md) | Every session close is a dispute — 24h MOR lock leak |
