# Pistachio Changelog

> Note (2026-06-11): entries for v0.24.0 through v0.29.1 are missing — that work is summarized under v0.30.0. Tags exist for each version in the private repo. Also note the v0.30.1 tag was cut without a `Cargo.toml` version bump, so v0.30.1-tagged builds self-report `0.30.0`.

## Unreleased
- **Fix.** Early port binding, accurate RPC rate limit banner.
- **Fix.** Streaming defaults off — providers return the full response, not per-token, so SSE streaming only simulates incremental delivery.

## v0.30.1 (2026-06-02)
- **Feature.** Synthetic `rawResponse` for streaming chat cards.

## v0.30.0 (2026-06-01)
- **Feature.** SSE streaming for `/v1/chat/completions` — `stream: true` yields incremental content chunks, thinking blocks, and a `_pistachio` metadata event before `[DONE]` with session/provider/stake/usage/latency.
- **Feature.** Streaming model failover — up to 6 attempts on retriable errors (sessions_not_synced, provider_timeout, empty response), auto-switches to next staked model with transition message.
- **Feature.** Streaming settings toggle in Chat UI, default on.
- **Feature.** Benchmark command (`pistachio benchmark`) — HTTP throughput testing against any gateway with concurrent lanes, tiered prompts, JSON export, report generator.
- **Feature.** `pistachio doctor` — single readiness diagnostic (wallet, RPC, ETH, MOR, pass, sessions, providers).
- **Feature.** Auto-reclaim toggle with preference persistence and sidebar status.
- **Feature.** Core Models template — 13 proven models, 7 MOR, balanced fill.
- **Feature.** RPC endpoint hiding (`HIDE_RPC_ENDPOINTS`, `HIDE_RPC_MESSAGE`) for hosted gateways.
- **Fix.** `operations::get()` runs zombie GC — stuck reclaim operations no longer survive indefinitely.
- **Fix.** Panic-safe double-spawn for reclaim — panics mark operation Failed instead of Running forever.
- **Fix.** Provider endpoint shown on sessions list.
- **Fix.** Claim fallback to chain cache, race condition fix, 2-min expiry buffer.
- **Fix.** Reclaim resume_refresh on all exit paths, allow reclaim while plan runs.
- **Fix.** Stock templates always sync to code on startup.
- **Fix.** Docker context cut from 4.9GB to 327MB (`.dockerignore` excludes `.build-deps/**/target/`).
- **Fix.** Dockerfile `ARG CACHEBUST` for Depot layer cache busting.

## v0.23.13 (2026-05-22)
- **Fix.** Strip `session_id` from chat request body before forwarding to provider — litellm-backed providers reject unknown keys, causing 400 errors on all inference through claimed lanes. Affects both chat and stream paths.

## v0.22.3 (2026-05-19)
- **Feature.** Telemetry store — every inference, session open, and session close persisted to SQLite. Filterable by model, session, event type. Sortable columns, click-to-expand detail, pagination (100/250/500/1K). Copy as JSON or Markdown for support. Version field on every event.
- **Feature.** In-app Provider Limits page documenting provider architecture, token caps, concurrency reality, known providers, and protocol gaps. Copy as Markdown.
- **Feature.** Docs landing page with cards for all docs (Pistachio+Morpheus, Provider Limits, TCP Protocol) and tools (API, Telemetry).
- **Feature.** Support page rebuilt with resource cards, external links, version info, and ticket system.
- **Feature.** RPC management embedded in Settings as a collapsible section.
- **Fix.** Close singleton scope changed from wallet-level to per-session — parallel closes no longer block each other.
- **Fix.** Chain cache anti-resurrection — `merge_from` filters active sessions against blacklist, `mark_closed` persists immediately.
- **Fix.** Blacklist cleanup uses unfiltered chain data (was incorrectly clearing on first merge).
- **UI.** Sidebar redesigned: 4 icon buttons (Settings, API, Support, Docs) with active-page highlighting. Wallet card with icon and title. "Base Network" status. Nav reordered (Monitor above Test). Admin group removed.
- **UI.** Models page renamed to "Model Bids". Provider addresses link to Basescan.
- **UI.** Plan Activity errors expandable with full detail and "View in Telemetry" link.
- **UI.** Settings page polished with icons, subtitle, max-width layout.
- **Docs.** CHANGELOG filled in v0.19.8 through v0.22.2. README broken link fixed.

## v0.22.2 (2026-05-19)
- **Fix.** Chain session cache invalidated after close — session counts update immediately in the UI instead of waiting for the next 5-minute background refresh.
- **Fix.** Plan targets and budget stats hidden when autostaker is not running. Previously they showed stale data from the last active plan.
- **Fix.** Claim route resolves model display name to hex ID correctly (was comparing name string vs hash, always mismatching).

## v0.22.1 (2026-05-19)
- **Feature.** Claim event logging with timestamps, events API endpoint, demo autostake template (30 MOR across 3 models).
- **Feature.** TypeScript client SDK (`@drm3/pistachio-client`) — session claim, inference, release lifecycle.
- **Feature.** Session Claim API — consumer lane mutex with claim/release/mine endpoints, SQLite persistence, auto-release background task.
- **Feature.** TCP Protocol reference page in-app with Mermaid lifecycle diagram, shared Mermaid component, v0.23 roadmap doc.
- **Feature.** Claims UI page, dashboard card, SessionTracer TCP trace integration.
- **Fix.** TCP Protocol page separates Morpheus protocol spec from Pistachio config sections.
- **Fix.** Model name in chat metadata — own line, larger, scannable.
- **Fix.** Plan activity hover preserves row color instead of replacing with stone background.

## v0.22.0 (2026-05-18)
- **Feature.** TCP protocol observability — every TCP interaction logged with connect/write/read timing, error classification, session/bid/model correlation.
- **Feature.** MOR-RPC protocol reference — all 9 methods, error constants, ECIES construction, capacity model documented.
- **Feature.** Session tracing — per-session TCP event feed in SessionTracer, protocol + inference log correlation.
- **Feature.** Inference log detail — session ID, provider address, latency, token counts, errors shown inline in Activity Log.
- **Fix.** Provider timeouts bumped — 60s init, 90s prompt, 90s legacy send (was 30s/60s/30s). Reduces false timeouts on slow providers.
- **Fix.** Circuit breaker removed from `get_endpoint()` — was causing a death spiral where 50+ failures blocked all provider lookups even though the endpoint existed.

## v0.21.0 (2026-05-18)
- **Feature.** Docker Hub distribution. GHCR image, binary, marketplace templates, cost table.
- **Feature.** Persistent Fly volumes with configurable wipe-on-boot (`WIPE_ON_BOOT=true` for demo, `false` for prod).

## v0.20.0 (2026-05-18)
- **Feature.** In-app DRM3Pass NFT mint — one-click onboarding with gas estimate, on-chain pass capacity fallback when Explorer is down.
- **Feature.** Grouped plan templates by use case (Capability, Use Case). New Template button for custom staking plans.
- **Feature.** Gateway auth gate — pretty login page, 7-day session cookie, ALLOWED_HOSTS host protection.
- **Fix.** Pass gate enforcement — server-side capacity check blocks staking with 0 capacity. Was dead code before.
- **Fix.** Demo stays open — auth gate only fires for non-demo gateway instances.

## v0.19.8 (2026-05-17)
- **Feature.** Production banner color differentiation, `ALLOWED_HOSTS` host-level protection for gateway deployments.
- **Docs.** Gateway deployments guide, auth strategy, deploy-your-own instructions.

## v0.19.7 (2026-05-17)
- **Feature.** Gateway instance identity system. New `GATEWAY_INSTANCE` env var separates auth model (local vs gateway) from instance branding (demo vs prod vs custom). Same binary, zero recompilation — configuration via env vars only.
  - `GATEWAY_INSTANCE=demo`: green "LIVE DEMO" banner with pulsing badge, SKU `pistachio-demo`
  - `GATEWAY_INSTANCE=prod`: subtle "PROD" label, SKU `pistachio-prod`, no demo links
  - Any custom value (e.g. `acme`): shows instance name, SKU `pistachio-{name}`
  - Unset: backward compatible, behaves as demo
- **Feature.** `GATEWAY_BASE_URL` env var for OG tag base URL. Defaults to `https://pistachio.inference.drm3.network`. Set to your domain for custom deployments.
- **Feature.** `fly.prod.toml` — production Fly.io config (2 CPU, 2GB RAM, higher concurrency). Deploy with `fly deploy --config fly.prod.toml`.
- **API.** SDK status endpoint (`/inference/api/sdk/status`) now includes `instance` field (nullable string).

## v0.19.6 (2026-05-17)
- **Fix.** `no_endpoint` error after background chain refresh when provider uses address delegation. Morpheus providers can have a marketplace/bid address that differs from their on-chain session address. After the 5-min chain refresh, the session pool used the on-chain address, but the endpoint map only knew the marketplace address — causing `get_endpoint()` to return None. The inference path now bridges the gap via bid_id lookup in the marketplace and caches the mapping. Verified 410/410 = 100% success rate over 10 minutes across multiple chain refresh cycles.
- **Template.** Added "All-in Qwen 3.5 35B" stock template — `qwen35-35b-a3b`, percentage mode 100%, 25 MOR per session, unlimited lanes. Stakes as many sessions as available MOR allows.
- **Docs.** Provider Address Delegation section added to provider-communication.md, session-lifecycle.md, pistachio-morpheus-protocol.md (sequence diagram updated), and CLAUDE.md. The endpoint bridge step is now visible in the inference sequence diagram.
- **UI.** Updated `no_endpoint` error message to suggest retrying ("The provider may be offline or restarting. Try again in a moment.").

## v0.12.1 (2026-04-22)
- **Fix.** Dashboard and Wallet now show the correct staked MOR for wallets with long session histories. The chain-session cache was timing out on wallets with more than ~2,500 historic sessions, publishing an empty snapshot that read as "0 staked" alongside the correct free balance. The cache now enumerates up to 20,480 historic sessions and runs on a 45-second refresh budget, which covers every currently observed wallet. No behavior change for small wallets.

## v0.12.0 (2026-04-22)
- **Internal.** v0.12.0 writer consolidation has started. Manual single-session close now routes through `operations::close::run_close`, wallet withdraw now routes through `operations::withdraw::run_withdraw`, and the operation registry has a scoped singleton gate so duplicate reclaim starts for the same wallet attach to the existing operation instead of launching a second writer.
- **Internal.** Added registry tests for scoped singleton behavior. Different wallets can run independently; a second running operation with the same kind and wallet scope reuses the existing operation id.
- **Internal.** Added a process-local chain-session cache. It refreshes from direct chain enumeration in the background, refuses stale publishes after write invalidation, and feeds `/admin/api/sessions`, `/admin/api/sessions/expired`, `/admin/api/models`, and the pass-capacity check.
- **Fix.** Chain session enumeration now uses an internal deadline and returns partial accumulated rows instead of cancelling the whole fan-out on timeout.
- **Internal.** Session-manager background refresh no longer closes expired sessions or withdraws stakes directly. Reclaim/close/withdraw writes are owned by `crate::operations::*`.
- **Internal.** Preventive restake is now routed through `operations::stake::run_auto_restake` instead of keeping a signer/write body inside the session refresh loop.
- **UI/API.** Unknown hex model ids now resolve to `Pending model lookup...` with `suppressFromGrouping: true`, so unresolved on-chain model ids do not become fake standalone model groups.
- **Fix.** Reclaim and manual close now require a provider-signed `session.report` before submitting `closeSession`. The old user-signed fallback is classified as `provider_report_required` when the Diamond returns `InsufficientRightsForOperation(address,address)` (`0x2e980d14`). Expired-session totals also fall back to emitted row stake when chain enumeration is partial and Cashew's aggregate is stale, so the UI cannot show rows with `0.0000 MOR to reclaim`.

## v0.11.21 (2026-04-22)
- **Internal.** Receipts store gains a `chain_session_id` column and the reconciler now links the chain session id onto a local-open row by matching tx_hash instead of inserting a duplicate row. Closes a latent schema bug where every reconciled session could live in the table twice: once keyed by tx_hash (rich data) and once keyed by chain session id (empty data). New handlers that need to look up a receipt by either key get explicit helpers (`get_by_tx_hash`, `get_by_chain_session_id`).
- **Internal.** `record_close` is now keyed by `chain_session_id` instead of the PK. A UI-driven close of a reconciled session now reliably flips the matching receipt row; previous behavior silently no-op'd for every locally-opened row because the PK held the tx hash while the caller passed the chain session id.
- **Internal.** Automatic idempotent schema migration on first launch. PRAGMA user_version gates the upgrade; existing pre-v0.11.21 databases get the column added in place, duplicate pairs merged (rich data kept, sparse reconciler twin deleted), and cross-device sparse rows backfilled with chain_session_id from the PK. No user action required.
- **Internal.** Receipt store grows `set_opened_block_if_unset` so the reconciler can cheaply backfill the block hint after linking, without a full `record_open` round-trip.
- **Internal.** Expired-sessions handler now emits `chain_session_id` as the UI `sessionId` field when available (falls back to PK for rows not yet reconciled), and dedups Cashew's claimable list against local receipts on the chain session id.

## v0.11.20 (2026-04-22)
- **Breaking (API).** `/admin/api/wallet` is balances-only. Session totals moved to `/admin/api/sessions`. Integrators for session data must migrate.
- **Breaking (API).** `/admin/api/sessions/expired` now emits a top-level `partial` boolean. Shape-strict clients may need an update.
- **Fix.** A transient chain RPC blip no longer erases Cashew-known expired sessions. Partial chain enumeration is advisory, not authoritative.
- **Fix.** Reclaimable MOR shows up even when Cashew is unreachable. Chain-only rows carry the real stake from chain, not a placeholder zero.
- **Fix.** `/admin/api/sessions/expired` total now comes from chain stake, fixing cases where real claimable MOR read as zero.
- **Internal.** Chain session enumeration is bounded to 8 seconds. On deadline, the endpoint falls back to Cashew and flags the response partial.
- **Security.** Reduced-mode UI fallback (setup and error modes) now rejects request paths that contain `..` segments. Previously a crafted URL could escape the UI directory and read arbitrary files. The filesystem branch uses a sanitizing static file server; the embedded branch looks up assets by exact name so parent references have no effect.
- **Internal.** New release preflight check blocks the build if the UI references session fields that were removed from the wallet endpoint in v0.11.17. Those totals live on the sessions endpoint now; the guard prevents the regression pattern from coming back.
- **UI.** Splash no longer hangs when Cashew is slow to respond. The UI proceeds after 5 seconds regardless, and sessions keep hydrating in the background with per-tile skeletons until real numbers arrive.
- **UI.** Dashboard Claimable tile restored. The 6-cell balance grid (Available, Staked, Claimable, On Hold, Total, ETH) is back with the corrected total including claimable MOR from expired sessions.
- **UI.** Wallet page shows Claimable alongside Staked, included in the Total card. Skeletons replace authoritative zeros on cold boot until each endpoint resolves at least once.
- **UI.** Dashboard header and balance grid now share the same wallet-connected gate, so a cold boot never shows "Connect a wallet" alongside a staked-MOR total.
- **UI.** Chat model picker preserves your manual selection across background sessions refreshes. Automatic default now steps aside once you pick a model yourself.

## v0.11.19 (2026-04-22)
- **Internal.** The static model catalog (`model-catalog/catalogs/mor-gateway.json`) now contains only static metadata: id, display name, context window, capabilities, tiers, permanent annotations. Runtime fields (`status`, `lanes`, `lastVerified`, `testResults`) have been dropped from the JSON. They are surfaced at request time by `/admin/api/models`, which merges catalog metadata with live session and provider state in one authoritative response.
- **Internal.** `StaticModel` now rejects unknown JSON fields. A new field added to the catalog without a matching struct declaration fails to parse at startup instead of silently no-op'ing. This closes a class of drift bug where catalog edits appeared to land but did nothing.
- **UI.** The Models page now reads from a single backend endpoint. The previous three-way merge across `/catalog/models`, `/api/models`, and `/health` is gone, which removes transient inconsistencies during cold boot. One fetch per page refresh.
- **UI.** The "Not in catalog. Add to mor-gateway.json" placeholder is no longer shown. The backend is authoritative for model existence; a model that does not appear in `/admin/api/models` does not exist.
- **Breaking (internal).** The `/admin/catalog/models` endpoint has been removed. Its only caller was the UI's catalog client, which has been migrated to `/admin/api/models` in the same release. `/admin/catalog/export` remains for bootstrapping new provider catalogs.

## v0.9.51 (2026-04-19)
- Fix: hosted demo chat would 401 with "session expired" even after a successful AuthGate login. Root cause was an early-return in App.tsx — when the backend reported `mode === 'full'` (gateway with verified wallet+pass), the auto-fetch of the gateway API key was skipped, leaving `setGatewayKey()` empty and every inference call going out without an Authorization header. Reorder so the key fetch always runs whenever `isGateway`, regardless of mode.

## v0.9.50 (2026-04-19)
- Wallet glance strip now sits at the top of the Chat page on every viewport. Three cells: stakes count, MOR staked, MOR locked (claimable + on-hold). Especially useful on narrow viewports and the live demo where the sidebar collapses and users couldn't otherwise see their stake state without leaving the chat surface.
- Dashboard wallet strip is now a responsive grid (2 cols on phones, 3 on tablets, 6 across on desktop). Old shape was flex-wrap with inline vertical dividers that dangled at wrap boundaries; now grid-backed dividers always sit between adjacent cells.
- Auth + error messaging tightened so the gateway never blames users when we're misconfigured. The 401 message no longer names "Bearer" or "API key" (was: "Authentication required. Provide an API key via Authorization: Bearer <key>" → now: "Access denied. Sign in or check back later."). Same neutral language for 403 admin-only rejections. The Chat error renderer translates auth errors into "Your session expired or could not be verified. Please refresh the page and sign in again." instead of showing the raw API string.
- AuthGate copy made neutral: prompt is "Enter your access key to continue" instead of leaking that it's a Bearer-required gateway. Failure messages distinguish "could not verify" (neutral, possibly user OR backend at fault) from "service unavailable" without ever revealing which.
- ErrorBoundary hides technical details (raw stack, error message) behind a "Show technical details" toggle. Default visible content is "Something went wrong. Please try again." with Reload + Go Back. The escape hatch for support stays — copy-to-clipboard is one click — but users no longer see component stacks at first glance.

## v0.9.49 (2026-04-18)
- One-click in-app updates now work for curl-installed users too. The Update modal's "Install & Restart" button on a direct install downloads the latest matching binary from drm3-releases, verifies its SHA-256, atomically swaps it over the running binary, and prompts a restart. Brew users have been getting one-click since v0.9.47; this closes the gap for the curl/manual install path. macOS Gatekeeper note in `src/routes/update.rs` for future maintainers.
- UI lint pipeline restored. Project now ships an `eslint.config.js` (flat config, ESLint 9) plus `eslint`, `typescript-eslint`, `eslint-plugin-react`, and `eslint-plugin-react-hooks` as dev dependencies. `npm run lint` actually runs now and catches real bugs.
- Playwright stake-plans spec rewritten against the current "Auto-Staker" + selected-plan-banner UI. The old assertions hardcoded a "Starter 5x10" default plan that no longer exists; new spec asserts only stable shapes (banner present, Switch Plan card present, sidebar nav link present) so it survives plan-data evolution.

## v0.9.48 (2026-04-17)
- Maintenance release. Validates the auto-update path end-to-end — first real exercise of the Tauri updater since the wiring landed in v0.9.45.
- Lockfile sync from the v0.9.47 bump (`drm3-mor-app` and `rusty-mor-staked-inference-sdk` to `0.9.47` in the desktop `Cargo.lock`).
- No functional changes since v0.9.47.

## v0.9.47 (2026-04-17)
- First public binary release since v0.9.40. Tags v0.9.41 through v0.9.46 existed privately but never shipped to `drm3-releases`, so Homebrew-cask and curl-install users had been 7 releases behind. This release publishes darwin-arm64, darwin-amd64, linux-arm64, and linux-amd64 binaries for the full accumulated work: session-creation progress modal, Plan Turn Off fix, selected-plan banner, Dashboard MOR accounting, reclaim-as-operation with Cashew divergence detection, persisted divergence store + monitor page, `chain_writes` ledger + reconciliation worker + pasteable diagnostic report.
- Fmt and clippy housekeeping: `cargo fmt` across `chain_writes`, `divergence_store`, `lib`, `serve`, and `routes/*`; `#[allow(clippy::too_many_arguments)]` on `DivergenceStore::insert` (schema-shaped, intentional).

## v0.9.44 (2026-04-17)
- **`chain_writes` ledger.** Every successful on-chain write (reclaim, stake, close-single, withdraw) records a SQLite row in the same code path that accepted the tx receipt, *before* any Cashew wait. Pistachio can die mid-settle and the record survives. Rows are never deleted; they are the audit trail. The durable doctrine now lives in `docs/knowledge/drm3-platform/cashew.md`.
- **Reconciliation worker.** At boot, Pistachio reads every unreflected `chain_write`, does one Cashew fetch, and flips each row to reflected or leaves it pending. A background ticker repeats every 30s. When Cashew catches up, matching divergences auto-resolve. This closes the "closed Pistachio, reopened, did we lose state" hole.
- **Divergence promotion.** A write that stays unreflected past 2 minutes gets a `cashew_reflection_missing` divergence row automatically. The monitor page surfaces it. No manual action needed.
- **Pasteable diagnostic report.** `GET /admin/api/diagnostic-report` emits markdown with Pistachio version, Cashew URL, blocks behind, stuck-write counts by age (15m, 1h, 24h), per-row pending writes, unresolved divergences, and an interpretation hint that distinguishes lag from architectural brokenness. "Copy diagnostic report" button on the Divergences page puts it on the clipboard.
- **Cashew doctrine doc**: what Cashew is, what it is not, what Pistachio owns durably, recovery semantics, and how to tell a Cashew bug from indexing lag. This now lives at `docs/knowledge/drm3-platform/cashew.md`.

## v0.9.43 (2026-04-17)
- **Cashew divergences are now durable.** Every drift detected by a mutating operation is written to `~/.pistachio/pistachio.db` in a new `divergences` table, alongside templates. Surviving a `pistachio serve` restart makes "Cashew has been wrong for 2 hours" observable for the first time. `GET /admin/api/divergences` and `POST /admin/api/divergences/:id/resolve` expose the store.
- **Divergence monitor page** at `/admin/divergences` lists every unresolved divergence with age, affected session ids, settle timing, and a "stuck over 15m" counter that goes amber at 15m and red at 1h. Each row has a Resolve button. The Cashew drift banner on the Sessions page now reads from this store and links to the page.
- Reclaim runner inserts a row whenever the post-close settle window ends with stale ids or an unreachable Cashew, and returns the row id in the operation's `cashewDivergence` payload so the UI can cross-reference.

## v0.9.42 (2026-04-17)
- **Reclaim runs as a background operation, not a blocking request.** Clicking "Reclaim All" returns immediately with an operation id and opens a progress modal that tails live logs filtered to just that operation. Progress counters tick per session. Replaces the old 30s spinner-only flow.
- **Cashew-is-not-always-right doctrine, made visible.** After close-expired, the runner polls Cashew for up to 15s waiting for it to re-index the closes. If Cashew still reports the sessions as live, the terminal payload carries an explicit `cashewDivergence` block and the runner emits a warn log. A new banner on the Sessions page hydrates from recent logs at app boot so drift stays visible across navigation and hard refreshes, not only while the modal is open.
- **Operations registry** (`src/operations/mod.rs`): in-memory, ULID-keyed, 15-min GC. Every multi-step op we add next rides on this shape. `POST /admin/api/operations/reclaim`, `GET /admin/api/operations/:id`, `GET /admin/api/operations` are live.
- **Single authoritative apply.** The reclaim op's result embeds the post-close state the server just observed. The UI calls `applyAuthoritativeState(snap)` once instead of three parallel refreshes that raced Cashew.
- Legacy `POST /admin/api/sessions/close-expired` is preserved as a thin wrapper so CLI and script callers keep working with the same response shape.

## v0.9.41 (2026-04-17)
- **Session creation progress modal** replaces the toast + silent retry loop. One modal owns the whole flow with three observable stages: submitting, syncing, ready. The ready transition fires only when `/api/sessions` actually contains a session with `openedAt` at or after the sync anchor, so success is never claimed before it is visible.
- **Plan Turn Off fix.** `PlanManager::stop()` now clears the in-memory plan and model statuses, so `/api/plan` no longer reports the last plan after shutdown. UI also gates template highlighting on `managerState === 'running'` as a defensive guard.
- **Selected-plan banner** above the template grid. Bright green with plan name when active, muted "None selected, auto-staking off" when idle. One source of truth for what the auto-staker is doing.
- **Dashboard MOR accounting.** Adds on-hold and total columns so the dashboard strip reconciles with `/wallet` and basescan. Previously on-hold MOR (post-close 1-day lock plus withdrawable) only appeared on the Wallet page.

## v0.5.35 (2026-04-02)
- **Key registry** — fetches published DRM3 signing keys from status.drm3.network
- **Cashew key verification** — checks receipt public_key against published keys on every read
- Verification timing reported in health endpoint (`cashew_verification.verification_ms`)
- Warn-only on unknown signer (data still usable, logged)
- Background hourly key refresh from /.well-known/drm3-keys.json

## v0.5.31 (2026-04-01)
- Staking comparison documentation
- Provider session handling improvements
- UI layout fixes (marketplace, sidebar)

## v0.5.21 (2026-03-31)
- Route helper cleanup (removed 74 lines unused code)
- Inference routing fixes

## v0.5.9 (2026-03-30)
- Cashew provenance receipt verification on marketplace reads
- Health endpoint extended with cashew dependency status
- Session loading from custom domain (fixed workers.dev 401)

## v0.5.4 (2026-03-29)
- Pistachio Pass Gen 7 contract support
- NFT pass capacity tiers (Starter through Diamond)
- DRM3 Health Protocol implementation

## v0.5.2 (2026-03-28)
- DRM3 Auth integration
- Wallet-signed requests to Cashew
- Free tier requires claiming DRM3Pass NFT

## Earlier
See git log for full history.
