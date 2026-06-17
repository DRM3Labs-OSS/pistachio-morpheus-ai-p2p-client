# Install Pistachio

Pistachio is a local gateway and dashboard for Morpheus inference. The server
listens on `localhost:19377` by default. This is the open-source build, so you
install it by **building from source**.

## Build from source

Requirements: Rust (stable 1.75+, via [rustup](https://rustup.rs)) and Node.js 22+.

```bash
git clone https://github.com/drm3labs/pistachio
cd pistachio

# Build the binary
cargo build --release

# Build the embedded web UI (required, or the dashboard is blank)
cd ui && npm install && npm run build && cd ..
```

The binary is at `./target/release/pistachio` (add it to your `PATH`, or run it by
path).

## First Run

Configure a staking wallet private key:

```bash
pistachio config set private-key
```

The key is stored locally in:

```text
~/.pistachio/config.toml
```

Or set it via the `PISTACHIO_PRIVATE_KEY` environment variable. Either way, the
wallet needs **MOR** (locked to open sessions, returned on close) and a little
**ETH on Base** for gas. There is no NFT, pass, account, or signup.

Then start the server:

```bash
pistachio serve
```

Open:

```text
http://localhost:19377
```

## Config File

Current config path:

```text
~/.pistachio/config.toml
```

## Environment Variables

| Variable | Purpose |
|---|---|
| `PISTACHIO_PRIVATE_KEY` | Staking wallet private key. Or use `pistachio config set private-key`. |
| `PISTACHIO_PORT` | Server port, default `19377`. |
| `MORPHEUS_RPC_URL` / `BASE_RPC_URLS` | Override the Base JSON-RPC endpoint(s); defaults to free public RPCs. |

## Verify Installation

After building and configuring your wallet, run the readiness check:

```bash
pistachio doctor
```

This checks wallet, RPC, ETH gas, MOR balance, sessions, and provider availability
in one shot. Fix any issues it reports before proceeding.

## Next

Continue with [Getting Started](../../GETTING_STARTED.md).
