# Releasing Pistachio (GitHub Releases + macOS App)

All release artifacts for Pistachio — CLI/server tarballs for macOS & Linux plus the native macOS desktop app (`.app`, `.dmg`, `.zip`) — are built and published directly from this single repository via **GitHub Releases** (`.github/workflows/release.yml`). There is no npm package or separate release repo.

## Automated Release Flow

1. Add a `## vX.Y.Z (YYYY-MM-DD)` section at the top of `CHANGELOG.md`.
2. Run the release helper to bump `Cargo.toml` and `ui/package.json`, sync `Cargo.lock`, and run local checks:
   ```bash
   npx tsx scripts/release.ts 1.0.0 --tag
   ```
3. Push `main` and the annotated tag:
   ```bash
   git push origin main v1.0.0
   ```
4. GitHub Actions (`.github/workflows/release.yml`) automatically builds and attaches:
   - `Pistachio-vX.Y.Z-macos-arm64.dmg` & `.zip` (Apple Silicon desktop app)
   - `Pistachio-vX.Y.Z-macos-x86_64.dmg` & `.zip` (Intel Mac desktop app)
   - `pistachio-vX.Y.Z-aarch64-apple-darwin.tar.gz`
   - `pistachio-vX.Y.Z-x86_64-apple-darwin.tar.gz`
   - `pistachio-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz`
   - `pistachio-vX.Y.Z-aarch64-unknown-linux-gnu.tar.gz`
   - `SHA256SUMS.txt`

## Local macOS `.app` & `.dmg` Build

```bash
# 1. Build embedded UI + Rust release binary
(cd ui && npm ci && npm run build)
cargo build --release --locked

# 2. Build Pistachio.app, .zip, and drag-to-Applications .dmg
./packaging/macos/build-macos-app.sh --version 1.0.0 --out-dir dist/macos
```

### Optional Apple Developer ID Signing & Notarization

Without signing secrets, `build-macos-app.sh` ad-hoc signs `Pistachio.app` (`codesign --sign -`). To enable full Gatekeeper signing and notarization in GitHub Actions, set these optional repository secrets:

- `APPLE_SIGNING_IDENTITY` — e.g. `Developer ID Application: ...`
- `APPLE_ID` — Apple Developer account email
- `APPLE_TEAM_ID` — 10-character Apple Team ID
- `APPLE_APP_SPECIFIC_PASSWORD` — App-specific password for `xcrun notarytool`
