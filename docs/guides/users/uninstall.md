# Uninstall Pistachio

## macOS Desktop App

```bash
# Quit the app first.
rm -rf "/Applications/Pistachio.app"
```

## Homebrew CLI

```bash
brew uninstall pistachio
brew untap drm3labs/drm3
```

## Linux

Remove the installed binary from the path chosen by the installer, usually:

```bash
rm -f ~/.local/bin/pistachio
```

## Remove Local Data

Current data/config:

```bash
rm -rf ~/.pistachio
```

Legacy data/config, if present:

```bash
rm -rf ~/.mor
```

This deletes local config, wallet private key storage, local SQLite stores, gateway keys, and cached signer material. It does not affect on-chain MOR or sessions.
