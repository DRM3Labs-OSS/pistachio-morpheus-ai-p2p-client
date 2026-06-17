# Pistachio Documentation

New here? Start with the repository [README](../README.md), then
[GETTING_STARTED.md](GETTING_STARTED.md) for a copy-paste first run.

## Start Here

| Need | Read |
|---|---|
| What Pistachio is | [../README.md](../README.md) |
| Step-by-step first run | [GETTING_STARTED.md](GETTING_STARTED.md) |
| High-level architecture map | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Contribute (build, test, lint, PRs) | [../CONTRIBUTING.md](../CONTRIBUTING.md) |
| Fork and rebrand | [FORKING.md](FORKING.md) |
| Product overview | [product/pistachio/overview.md](product/pistachio/overview.md) |
| Install | [guides/users/install.md](guides/users/install.md) |
| First inference | [guides/users/getting-started.md](guides/users/getting-started.md) |
| Auto-staker and templates | [guides/users/auto-staker.md](guides/users/auto-staker.md) |
| Auth model (local vs gateway) | [guides/users/authentication.md](guides/users/authentication.md) |
| Gateway mode and API keys | [guides/operators/README.md](guides/operators/README.md) |

## Architecture (as-built)

| Topic | Doc |
|---|---|
| API surface (all endpoints) | [architecture/pistachio/api-surface.md](architecture/pistachio/api-surface.md) |
| Session state schema | [architecture/session-schema.md](architecture/session-schema.md) |
| State machines (FSMs) | [architecture/state-machines.md](architecture/state-machines.md) |
| Session claims | [architecture/pistachio/session-claims.md](architecture/pistachio/session-claims.md) |
| Session lifecycle | [architecture/session-lifecycle.md](architecture/session-lifecycle.md) |
| Nonce strategy | [architecture/nonce-strategy.md](architecture/nonce-strategy.md) |
| Provider communication | [architecture/pistachio/provider-communication.md](architecture/pistachio/provider-communication.md) |
| Provider concurrency | [architecture/provider-concurrency.md](architecture/provider-concurrency.md) |
| Wallet accounting | [architecture/pistachio/wallet-accounting.md](architecture/pistachio/wallet-accounting.md) |
| Blockchain stack | [architecture/blockchain-stack.md](architecture/blockchain-stack.md) |
| Morpheus protocol | [architecture/pistachio-morpheus-protocol.md](architecture/pistachio-morpheus-protocol.md) |
| TCP streaming prefactor | [architecture/streaming-tcp-prefactor.md](architecture/streaming-tcp-prefactor.md) |

## Knowledge (durable reference)

| Topic | Doc |
|---|---|
| Morpheus contracts | [knowledge/morpheus/contracts.md](knowledge/morpheus/contracts.md) |
| MOR RPC protocol | [knowledge/morpheus/mor-rpc.md](knowledge/morpheus/mor-rpc.md) |
| Session economics | [knowledge/morpheus/session-economics.md](knowledge/morpheus/session-economics.md) |
| Provider behavior | [knowledge/morpheus/provider-behavior.md](knowledge/morpheus/provider-behavior.md) |
| Inference protocol | [knowledge/morpheus/inference-protocol.md](knowledge/morpheus/inference-protocol.md) |

## Other

| Folder | What |
|---|---|
| [known-issues/](known-issues/) | Active and resolved issues, plus a provider-limitations summary |
| [models/](models/) | Model rankings |
| [proposals/](proposals/) | Morpheus protocol proposals |
| [reports/](reports/) | Historical provider stress-test reports |
| [roadmap/backlog/](roadmap/backlog/) | Planned but not actively scoped |
| [security/](security/) | Security model |

## Rules

- One canonical doc per subject.
- Architecture docs describe what IS. No roadmap language.
- Historical docs must say they are historical.
