# Product Decisions

The deliberate, load-bearing choices behind Pistachio. Each is as-built.

## Wallet-only identity - no account, no NFT, no pass

In this build there is no DRM3 account, no NFT or access pass, and no signup.
Identity is your wallet; access is your MOR balance and Base gas. Once a funded
wallet is configured, the UI goes straight to the dashboard - there is no account
or pass gate.

Why: it keeps Pistachio a permissionless Morpheus client. The chain already
provides identity (your address) and authorization (your staked MOR). Adding an
account layer would reintroduce a middleman the direct-to-chain design exists to
avoid.

> The internal DRM3 build adds infrastructure coupling (explorer, scanner,
> status, snapshot CDN, provenance-on-by-default, an app-level OFAC geofence).
> None of that is in this OSS edition. See the repo [README](../../README.md)
> "What differs from the private build".

## Not a decision: MOR is collateral (this is Morpheus protocol economics)

This is here only to head off a common misread - it is **not** a Pistachio design
choice. It is how the Morpheus protocol itself works, and every Morpheus client
inherits it. You lock MOR to open a session and get it back (minus a small
protocol fee and ETH gas) when the session closes; providers are paid by Morpheus
protocol emissions, not from your stake. So per-token inference cost is
effectively zero and cost is dominated by ETH gas per open/close cycle, which is
why staking more per session (longer sessions, fewer cycles) spends less on gas
and fees. Pistachio does not decide any of this; it just reflects it. See
[overview.md](overview.md) for the full economics.

## OpenAI- and Anthropic-compatible by default

The server exposes a drop-in OpenAI surface (`/inference/v1/chat/completions`,
`/inference/v1/models`) and an Anthropic surface (`/inference/v1/messages`,
translated to/from OpenAI internally). Existing OpenAI/Anthropic clients - and
Claude Code - work by changing only the base URL.

Why: adoption. The decentralized plumbing is hidden behind the interface
developers already use.

## Direct-to-chain, direct-to-provider - no proxy

Pistachio reads all marketplace, session, model, and balance state directly from
Base-chain contracts, and sends prompts straight to providers over TCP. There is
no intermediate cache or router service that could see prompts or become a point
of failure or trust. Do not add a proxy/router dependency.

## Wallet trust model (local vs gateway)

- **Local mode** (`pistachio serve`) binds to `localhost:19377` and requires no
  API key - it trusts the local user.
- **Gateway mode** (`GATEWAY_REQUIRE_AUTH=true`) requires Bearer tokens on
  inference endpoints, for headless/multi-tenant deployments.

See [../security/README.md](../security/README.md) for the full security posture.
