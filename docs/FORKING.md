# Forking Pistachio

Pistachio is MIT-licensed (see [`LICENSE`](../LICENSE)). You are free to fork,
rebrand, and redistribute it. This doc covers how distribution works and what is
intentionally kept as attribution.

## Distribution is build-from-source

This OSS build is the Rust SDK only: a CLI, an HTTP server, and the embedded web
UI. There is no desktop shell, no auto-updater, and no phone-home. You build it
from source and run the binary yourself.

To distribute a fork, publish your source and let users build it with
`cargo build --release` or `cargo install --path .`. Updates are manual: users
`git pull` and rebuild. See the README "Install on macOS" section for the full
walkthrough.

## What is kept as attribution (and why)

The MIT license does not require you to keep these, but the upstream project
ships with them as honest attribution. They are infrastructure-decoupled but
brand-attributed:

- **"Powered by DRM3 Labs Corp." footer / links** in the UI and SSR output.
- **The Pistachio name.**
- **The `drm3-provenance` name** (the optional, separately-licensed provenance
  crate - see the README "Provenance" section; it is NOT covered by this
  repo's MIT license).
- **Author credit** (`authors = ["DRM3 Labs Corp. <support@drm3.io>"]` in `Cargo.toml`).

## What is NOT required to run

You do not need a DRM3 account, an NFT/pass, or any signup to build and run this
binary. You need a wallet funded with MOR (to stake) and ETH on Base (for gas).
See the README for build/run instructions.

A paid RPC account is also not *required* - Pistachio ships with a free public
Base RPC failover pool. But for meaningful or production use you should configure
your **own** RPC key (e.g. Alchemy) via `BASE_RPC_URLS`, because the free public
endpoints rate-limit under real load.
