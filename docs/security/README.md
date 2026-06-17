# Pistachio Security

## Wallet Key Scope

Your private key controls both funds and identity:
- **On-chain:** MOR staking (financial — lock/unlock MOR, open/close sessions)
- **Provider protocol:** signs the MOR-RPC session handshake with each provider

A compromised staking key grants everything: it can move your MOR, open and
close sessions, and impersonate you to providers. Treat it as you would any
hot wallet key.

## Local Mode Security

In local mode (`pistachio serve`), the server binds to `localhost:19377`. No API keys are required — anyone with access to the machine can send inference requests. This is by design: local mode trusts the local user.

## Gateway Mode Security

Gateway mode (`GATEWAY_REQUIRE_AUTH=true`) requires Bearer tokens on all inference endpoints. Keys are managed via SQLite keystore at `~/.pistachio/keys.db`. Key format: `pst_` + 24 hex chars.

Current implementation stores gateway keys in plaintext in local SQLite and returns full keys from the admin API. Treat `keys.db` and the admin plane as sensitive. The target future design is hashed storage plus one-time key reveal.

## Config File Security

`~/.pistachio/config.toml` stores the wallet private key. File permissions are set to `chmod 600` (owner read/write only) on creation. Legacy installs may still have `~/.mor/config.toml`; do not commit either file.

## Staking Capacity

In this build, your staking capacity is simply your wallet's MOR balance. There
is no account, no pass, and no off-chain gate: if your wallet holds MOR on Base,
you can stake it to open inference sessions. The full stake returns when the
session closes (minus a small protocol fee and ETH gas — see
[KI-006](../known-issues/active/006-auto-staker-fee-drain.md)).

## Reporting

Please report security issues privately rather than opening a public issue for a
vulnerability. See the repository's security policy / contact channels.
