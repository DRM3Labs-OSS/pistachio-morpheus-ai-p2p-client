# Threat Model & Hardening

## The wallet key controls everything

Your private key controls both funds and identity:

- **On-chain (financial):** stakes/unstakes MOR, opens/closes sessions, withdraws
  held stakes.
- **Provider protocol:** signs the MOR-RPC session handshake with each provider.

A compromised key grants all of it: it can move your MOR, open and close
sessions, and impersonate you to providers. Treat it as a hot wallet key.

**Server pattern:** use a dedicated low-balance hot wallet that holds only the
MOR you intend to stake plus a little ETH for gas. Never put a main wallet key on
a server.

## Key storage

- The wallet key is stored in `~/.pistachio/config.toml`. Pistachio sets the file
  to owner-only permissions (`chmod 600`) on creation.
- Local SQLite stores live under `~/.pistachio/` (e.g. `pistachio.db`). Treat the
  directory as sensitive; do not commit any of it.
- Legacy installs may have `~/.mor/config.toml` - same handling.

## Trust boundaries

| Boundary | Posture |
|---|---|
| **Local mode** (`pistachio serve`) | Binds `localhost:19377`. No API key required - anyone with access to the machine can send inference requests. By design: local mode trusts the local user. |
| **Gateway mode** (`GATEWAY_REQUIRE_AUTH=true`) | Bearer tokens required on inference endpoints. Keys managed in a local SQLite keystore; key format is `pst_`-prefixed. |
| **Provider TCP** | Each provider is an independent, anonymous TCP service. It sees your prompts and your wallet address (you signed the handshake). It can be slow, broken, or hostile - see [gotchas.md](gotchas.md). |
| **Base RPC** | Reads/writes go through public RPC endpoints by default. An RPC can censor or lie about reads; the failover pool mitigates outages but not a malicious endpoint. Use your own trusted RPC (`MORPHEUS_RPC_URL`) for high-value operation. |

## Gateway key handling - current limitation

Gateway keys are currently stored in plaintext in local SQLite, and the admin API
can return full keys. Treat the keystore and the entire admin plane as sensitive,
and do not expose the admin plane publicly. A hashed-storage + one-time-reveal
design is planned (see [../roadmap/README.md](../roadmap/README.md)), not shipped.

## Provenance (optional)

With the off-by-default `provenance` cargo feature, each inference response can
carry an Ed25519-signed receipt so a consumer can verify the response came from
this instance. It is a no-op when the feature is off. The signing implementation
is the separately-licensed `drm3-provenance` crate (not MIT). See the repo
[README → Provenance](../../README.md#provenance).

## Hardening checklist

- Dedicated low-balance hot wallet only.
- Never expose the admin plane (`/admin/*`) to the public internet.
- Use a private RPC endpoint for production via `MORPHEUS_RPC_URL`.
- Run a single instance per wallet (in-memory state; multiple instances
  split-brain).
- Add a minimum-balance guard if running the auto-staker unattended (see
  [gotchas.md](gotchas.md) - fee drain).
