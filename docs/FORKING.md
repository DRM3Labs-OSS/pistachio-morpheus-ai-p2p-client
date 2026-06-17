# Forking Pistachio

Pistachio is MIT-licensed (see [`LICENSE`](../LICENSE)). You are free to fork,
rebrand, and redistribute it. This doc covers the one thing you need to change
to point a fork at your own release channel, plus what is intentionally kept as
attribution.

## Change ONE constant to point at your own release channel

The in-app self-update path (the "Install & Restart" button and
`POST /admin/api/update/install`) resolves release binaries from a single
GitHub `owner/repo`. That value lives in exactly one place:

```rust
// src/routes/update.rs
pub const RELEASE_CHANNEL: &str = "drm3labs/drm3-releases";
```

Every release/update code path reads `RELEASE_CHANNEL`. To repoint a fork at
your own published binaries, change this one line:

```rust
pub const RELEASE_CHANNEL: &str = "your-org/your-releases";
```

That is the only edit required to decouple the self-update flow from DRM3's
release infrastructure. The asset naming convention is
`pistachio-{darwin|linux}-{arm64|amd64}` with a sibling `.sha256`
(see `src/routes/update_install.rs`).

`drm3labs/drm3-releases` is **DRM3's** release channel today. Over time this is
expected to move to a Morpheus-community channel; when it does, the move is a
one-line change here.

## What is kept as attribution (and why)

The MIT license does not require you to keep these, but the upstream project
ships with them as honest attribution. They are infrastructure-decoupled but
brand-attributed:

- **"Powered by DRM3 Labs Corp." footer / links** in the UI and SSR output.
- **The Pistachio name.**
- **The `drm3-provenance` name** (the optional, separately-licensed provenance
  crate — see the README "Provenance" section; it is NOT covered by this
  repo's MIT license).
- **Author credit** (`authors = ["DRM3 Labs Corp. <support@drm3.io>"]` in `Cargo.toml`).

## What is NOT required to run

You do not need a DRM3 account, an NFT/pass, or any signup to build and run this
binary. You need a wallet funded with MOR (to stake) and ETH on Base (for gas).
See the README for build/run instructions.
