# Install Pistachio

Pistachio is a local gateway and dashboard for Morpheus inference. The server listens on `localhost:19377` by default.

## macOS

Desktop app:

```bash
brew tap drm3labs/drm3
brew install --cask pistachio-desktop
```

CLI only:

```bash
brew tap drm3labs/drm3
brew install pistachio
```

## Linux

```bash
curl -fsSL https://raw.githubusercontent.com/drm3labs/drm3-releases/main/products/pistachio/install.sh | sh
```

## First Run

Configure a staking wallet private key:

```bash
pistachio config set private-key
```

The key is stored locally in:

```text
~/.pistachio/config.toml
```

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

Legacy installs may still have `~/.mor/config.toml`; Pistachio reads it as a fallback and migrates toward `~/.pistachio`.

## Environment Variables

| Variable | Purpose |
|---|---|
| `PISTACHIO_PRIVATE_KEY` | Staking wallet private key. Prefer `pistachio config set private-key` for normal installs. |
| `PISTACHIO_PORT` | Server port, default `19377`. |
| `BASE_RPC_URLS` | Comma-separated Base JSON-RPC providers. |

## Verify Installation

After installing and configuring your wallet, run the readiness check:

```bash
pistachio doctor
```

This checks wallet, RPC, ETH gas, MOR balance, sessions, and provider availability in one shot. Fix any issues it reports before proceeding.

## Next

Continue with [getting-started.md](getting-started.md).
