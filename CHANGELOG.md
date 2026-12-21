# Pistachio Changelog

## v1.1.0 (2026-12-21)

- **Provider Reliability Defense: Client-Side Reputation, Zero-Gap Pre-Warming & Pre-First-Token Failover.**
  - Added persistent client-side provider reputation scoring (`src/provider_reputation.rs`, `GET /admin/api/providers/reputation`) tracking signed close-report reliability, stream success/drop rates, EWMA TTFT, and EWMA tok/s. Providers that repeatedly miss `session.report` (risking 24h dispute holds) are automatically quarantined for 24h, and flaky hosts enter a 15m cooldown.
  - Wired reputation-weighted bid selection into both single-session creation and Auto-Staker batch staking (`src/routes/sessions/create_helpers.rs`, `batch_helpers.rs`).
  - Upgraded Auto-Staker lane pre-warming (`src/plan/tick_renew.rs`, `PISTACHIO_PREWARM_SECS`, default `600s` / 10 min) with multi-lane fresh-count accounting so replacement lanes open before expiry without over-staking.
  - Added automatic pre-first-token failover across up to 3 sibling staked lanes in both streaming (`src/inference/stream/mod.rs`, `PISTACHIO_FIRST_TOKEN_TIMEOUT_SECS`) and non-streaming (`src/inference/chat/mod.rs`) inference paths before emitting any SSE bytes to clients.
- **First-5-Minute Onboarding: In-App Wallet Generator, macOS Keychain Custody & Quick Connect.**
  - Added `POST /admin/api/setup/generate-wallet` (`k256` OS CSPRNG) and native macOS Keychain key custody (`src/wallet_keychain.rs`, storing keys under `io.pistachio.wallet` instead of plaintext `~/.pistachio/config.toml`).
  - Upgraded `WalletSetupScreen` into a two-tab onboarding wizard (**Create New Wallet** with reveal/copy/download `.txt` backup & explicit custody confirmation + **Import Existing Key** + optional macOS Keychain toggle + Base funding / Aerodrome swap card).
  - Added **`QuickConnectCard`** in Settings and API Playground with live-detected one-click setup snippets for **Claude Code**, **Cursor**, **OpenAI SDK**, and **Anthropic SDK**, plus a live **Test Connection** probe.
- **Adoption & CI Hardening: Windows Release Target, Homebrew Packaging & Strict Clippy Gate.**
  - Added `x86_64-pc-windows-msvc` (`.zip`) to `.github/workflows/release.yml` alongside macOS (`arm64` / `x86_64` `.dmg`, `.zip`, `.tar.gz`) and Linux (`x86_64` / `aarch64` `.tar.gz`).
  - Added Homebrew Formula + Cask templates (`packaging/homebrew/`) and automated checksum generator (`scripts/generate-homebrew.sh`) bundled into every GitHub Release.
  - Cleared the entire `clippy` warning backlog and promoted `cargo clippy --all-targets -- -D warnings` to a hard CI gate; upgraded GitHub Actions workflows to Node 24-native action majors.

## v1.0.0 (2026-12-20)

- **Native macOS Desktop App & All-in-One GitHub Releases (`packaging/macos/`, `.github/workflows/release.yml`, `scripts/install.sh`, `scripts/release.ts`).**
  - Added a native Swift `WKWebView` + macOS menu bar app (`Pistachio.app`) bundling the Rust `pistachio` binary and embedded dashboard, packaged into drag-to-Applications `.dmg` and `.zip` installers for both Apple Silicon (`arm64`) and Intel (`x86_64`) Macs.
  - Added automated GitHub Releases workflow publishing macOS `.dmg`/`.zip` desktop apps, macOS & Linux (`x86_64` / `aarch64`) CLI/server tarballs, and `SHA256SUMS.txt` straight under this single OSS repository (zero npm dependency).
  - Added one-line GitHub Release installer (`scripts/install.sh`) with SHA256 verification and a strict TypeScript release helper (`scripts/release.ts`).
- **Auto-Reclaim ON by Default & Manual Reclaim Fix (`src/routes/operations.rs`, `src/routes/templates_prefs.rs`, `src/serve/plan_init.rs`).**
  - Fixed a bug where clicking **Reclaim Expired** manually switched `reclaim_mode` to `Manual` permanently until restart; manual reclaims now pause background refresh strictly via RAII `refresh_pause_guard()` while keeping Auto-Reclaim ON.
  - Fresh installs explicitly default `auto_reclaim = "true"` and `ReclaimMode::Auto` across both backend preferences and the UI.
- **Curated Live-Verified Stock Plans (`src/plan/templates.rs`, `ui/src/stores/planStore.constants.ts`, `docs/runbooks/staking-economics.md`).**
  - Streamlined stock Auto-Staker templates down to 3 rock-solid, live-tested Base mainnet plans: **`Rob's Playbook`** (`deepseek-v4-flash` 50% · `GLM 5.3 Flash` 30% · `Qwen 3 Coder 30B` 20% at `3 MOR/lane`), **`DeepSeek V4 Flash Starter (2×3 MOR)`**, and **`Frontier Swarm (16×5 MOR)`** (respecting the `8/8` single-provider concurrency HWM). Retired stale/offline single-host templates.
- **Zero-Cost Base Mainnet RPC Architecture (`$0/mo`, zero Alchemy required).**
  - Built a 10-peer capability-aware free Base mainnet RPC fleet (`src/rpc/pool.rs`, `src/rpc/bridge/mod.rs`) isolating `eth_getLogs` to log-capable peers while all 10 peers serve reads & full EIP-1559 writes under client-side `max_rps = 4`, `max_in_flight = 2` caps.
  - Added Multicall3 marketplace sync (`src/contracts/marketplace/multicall.rs`), cutting provider + bid sync to `< 2s` (~98% fewer RPC calls), cancel-safe singleflight + TTL read cache (`src/rpc/cache.rs`), pooled Alloy write transport (`src/rpc/alloy_transport.rs`), and `pistachio rpc-proxy`.
- **Built-in OpenAI-Proxying Morpheus Provider Node (`pistachio provider`) & Multimodal Passthrough.**
  - Native MOR-RPC TCP provider server (`src/provider_node/`) speaking `session.request`, `session.prompt`, `session.report`, and `network.ping` with secp256k1 ECDSA, go-ethereum ECIES, EIP-191 Base Diamond signatures, UTF-8-safe SSE proxying to any OpenAI-compatible upstream (OpenAI, OpenRouter, Together, Fireworks, Ollama, vLLM), on-chain registration & bid management, operator runbook, and E2E suites.
  - Full multimodal image & video passthrough (`modalities`, `image_config`, `images`, `videos`, 64 MB ECIES TCP framing with O(N) JSON framing) across both the API and embedded Chat UI (inline `<img>` & `<video>` rendering with download links), live-verified end-to-end against OpenRouter (`mistralai/mistral-nemo` + `google/gemini-2.5-flash-image`).
- **UX, Observability & Visual Identity.**
  - Added persistent global **`LiveLanesBar`** across every dashboard page backed by live `lanesInUse` telemetry, Live Logs syntax highlighting, README hero & architecture banners, macOS app icon, and GitHub social preview card.

## v0.35.2 (2026-12-19)

- **Security: Brute-force & timing-attack hardening on gateway sign-in and Bearer auth (`src/serve/login_page.rs`, `middleware.rs`).**
  - Added constant-time API key comparison (`constant_time_eq`) for `GATEWAY_API_KEY` and `GATEWAY_API_KEYS`.
  - Added per-IP failed-attempt rate limiting (`5` failed `/auth/login` attempts/min → `429 Retry-After: 60`; `20` failed `Authorization: Bearer` attempts/min → `429 Retry-After: 60`; cleared on valid sign-in).
  - Updated gateway Sign-In page styling to match Pistachio's obsidian 3px-radius theme.

## v0.35.1 (2026-12-19)

- **Performance & Reliability: Full `drm3-rpc-pool` failover + Multicall3 read batching (zero paid RPC needed).**
  - Wired `ContractClient::call_with_fallback`, `get_session`, and `get_mor_balance` straight through `drm3_rpc_pool::RpcPool` across 7 free Base mainnet RPC endpoints (`publicnode`, `drpc`, `mainnet.base.org`, `llamarpc`, `1rpc`, `meowrpc`, `tenderly`) with automatic 429 backoff and multi-endpoint failover.
  - Added read-only `Multicall3.aggregate3` session batching (`100` `getSession` reads per `eth_call`) in `SessionPool::load_from_contracts` and `WalletReader::enumerate_session_infos_filtered`, and skipped `getBid` lookups for already-closed historical sessions — cutting cold-boot RPC volume by ~200× (e.g. `16,066` calls → `~81` calls on wallets with 8,000+ historical sessions).
  - Persisted newly discovered closed session IDs before returning on partial refresh errors so closed-session cache progress is never discarded.

## v0.35.0 (2026-12-18)

- **UX: Bulletproof Chat model selector (`ModelDropdown` & `ChatStakeModal`).** Chat now shows **only available (staked & ready) models at the top by default**, with a persisted **Hide unavailable** toggle (ON by default). Unchecking it reveals unavailable models with a direct **`Stake →`** shortcut that opens Quick-Stake for that model without clobbering the active chat model. Updated `ChatStakeModal` to `0.1 MOR` minimum, sensible `1 / 5 / 20 / 50 MOR` presets, and accurate Base Diamond ~24h hold copy.
- **CI & Testing: In-process Mock MOR-RPC TCP Provider E2E suite (`tests/mock_provider_e2e.rs`).** Runs 100% offline in GitHub Actions CI with zero MOR or external network calls while exercising real TCP framing, secp256k1 ECDSA approval/report verification, go-ethereum ECIES encryption/decryption, token-live reasoning + content SSE streaming, `420K`-char (`~105K`-token) prompt integrity, provider concurrency-cap `no capacity` errors, and Claude Code Anthropic array `system` block conversion.
- **Feature: Opt-in Static Landing Page & Safe Public Demo Mode (`GATEWAY_DEMO_MODE=true`).** Serves an obsidian static HTML landing page at `/` with live `/inference/health` telemetry and an **"Enter App →"** CTA launching straight into the Morpheus splash screen and `/inference` demo view. Anonymous visitors get read-only catalog/status views + per-IP rate-limited Chat (`GATEWAY_DEMO_RPM`, default `10/min`), while all wallet/staking writes and sensitive admin routes remain strictly locked behind `GATEWAY_API_KEY`.
- **Feature: Per-provider lane cap (`PISTACHIO_MAX_LANES_PER_PROVIDER`, default `8`).** Single and batch session creation (`src/routes/sessions/create_helpers.rs`, `batch_helpers.rs`) now automatically spill multi-lane Auto-Staker plans across multiple live providers once any single host reaches 8 active/pending lanes, avoiding single-provider `502 no capacity` ceilings.

## v0.34.4 (2026-12-17)

- **Feature: Hands-free Auto-Withdraw in background Auto-Reclaim.** `run_auto_reclaim_pass` (`src/session/refresh_actions.rs`) now checks `getUserStakesOnHold()` on every refresh pass and automatically calls `withdrawUserStakes` whenever unlocked (`available_ > 0`) MOR is ready — even when Auto-Staker is OFF — completing the full hands-free lifecycle (`open → expire → provider-signed non-dispute close → ~24h Base Diamond hold → auto-withdraw to wallet`).
- **Docs & agent guardrails: Base Diamond ~24h hold gotcha.** Documented the live-verified Base mainnet `SessionRouter` behavior across `AGENTS.md`, `docs/security/gotchas.md`, `docs/architecture/session-lifecycle.md`, `docs/runbooks/staking-economics.md`, and session UI copy (`ExpiredSessionsCard`, `NewSessionModal`, `StakeRow`, `StakeSessionDetails`) so neither humans nor AI agents pull back active sessions early or churn rapid 5–10m test sessions.
- **Published 10-lane High-Water-Mark benchmarks.** Added single-provider concurrency (`8/8` clean, `439.4 tok/s` peak), sustained streaming speed (`171.3 tok/s`, `4,937` output tokens / `19.7K` chars), and context ceiling (`105K–143K` tokens) tables to `docs/runbooks/staking-economics.md`.

## v0.34.3 (2026-12-17)

- **Fix (Critical): Eliminated 24-hour MOR lock in background Auto-Reclaim.** `run_auto_reclaim_pass` (`src/session/refresh_actions.rs`) previously called `close_expired_session(sid, None)` without fetching the provider-signed `session.report`, forcing a unilateral user-signed dispute close that locked 100% of reclaimed MOR in the Morpheus 24-hour hold bucket (`hold_`). Auto-Reclaim now resolves the provider endpoint from `MarketplaceCache`, requests the provider-signed `session.report` for an instant non-dispute return to wallet, and defers closing freshly-expired (`<1h`) sessions if a provider report transiently fails instead of triggering a 24h lock.
- **Streamlined stock plans & updated Rob's Playbook.** Replaced the 26 legacy stock templates with 5 curated, live-verified OSS plans (`Rob's Playbook`, `20-Lane Frontier Swarm (100 MOR)`, `Coding & 128K Context (Qwen + GLM)`, `Starter (5-20 MOR)`, and `All-In Qwen 3 Next 80B`), automatically pruning retired stock templates while preserving user custom plans.
- **Updated live Base mainnet benchmarks.** Documented verified `105K–143K` real-token streaming needle-in-a-haystack results for `qwen3-next-80b`, `Qwen 3 Coder 30B`, `GLM 5.3 Flash`, `glm-5.2`, and `deepseek-v4-flash` in `docs/runbooks/staking-economics.md`.

## v0.34.2 (2026-12-17)

- **Large-context gateway headroom & streaming usage accuracy.** Raised Axum `DefaultBodyLimit` from `1 MB` to `10 MB` (`src/serve/router.rs`) to support `100K–1M` context prompts without HTTP 413, and added `prompt_tokens` fallback estimation in `chat_stream` when providers omit streaming usage. Added `100K` to the UI Context Probe ladder.
- **Cost-effective OSS Auto-Staker profiles & Staking Economics guide.** Added 3 battle-tested stock templates (`Frontier 20-Lane Rebalance (100 MOR)`, `Micro-Budget Starter (5-20 MOR)`, and `DeepSeek V4 Flash Swarm (20 Lanes)`) to `src/plan/templates.rs`, plus `docs/runbooks/staking-economics.md` documenting Base mainnet staking math, Mordiem vs frontier router economics, and verified `105K`-token needle-in-a-haystack benchmarks.
- **Real on-chain bid pricing in New Session modal.** Replaced hardcoded `136s/MOR` duration math in `NewSessionModal` and `SessionDurationPicker` with real per-bid `priceMorPerDay` calculation (`0.00315` stipend factor), added `10m`/`30m`/`1h`/`4h`/`24h` presets, unlocked sub-2-MOR stakes (`0.1 MOR` min), and added an expiry Auto-Reclaim notice.
- **UI color discipline & modal polish.** Replaced Dashboard's 7 competing neon card stripes with a cohesive 3-tone obsidian semantic palette (emerald for active/live, amber for collateral/staker, neutral stone for reference), surfaced `Auto-Staker` directly on the Dashboard, and unified `Modal` and `NewSessionModal` to one obsidian shell.

## v0.34.1 (2026-12-17)

- **Fix: Concurrency deadlock in `LaneManager::claim`.** Dropped the write lock on `self.active` before calling `available_models()` when a model's lanes are full (`active >= max`), eliminating a self-deadlock that froze lane claims and releases whenever concurrent requests exceeded staked lanes.
- **Fix: Streaming lane leak prevention.** Protected `chat_stream` with an RAII `LaneGuard` alongside `SessionReleaseGuard` and `InFlightGuard`, ensuring lanes and sessions are always released even if a streaming client disconnects mid-generation or fails during setup.
- **Feature: Token-live Anthropic Messages SSE streaming.** Implemented full `stream: true` SSE event streaming (`message_start`, `content_block_start`, `content_block_delta` for both `thinking_delta` and `text_delta`, `content_block_stop`, `message_delta`, `message_stop`) on `POST /inference/v1/messages`, plus support for Claude Code's array-of-blocks `system` prompt format.
- **Fix: OpenAI streaming compatibility.** Mirrored reasoning deltas into `delta.reasoning_content` alongside `delta.thinking` so external OpenAI/DeepSeek/vLLM SDKs and Pistachio UI both work natively; added support for multi-part `messages[].content` arrays and forwarded `temperature`, `top_p`, and `stop` on both streaming and non-streaming routes.
- **Fix: Marketplace 100-bid pagination & RPC 429 session protection.** Paginated `get_provider_active_bids` beyond 100 bids per provider (restoring providers with >100 offerings such as Mordiem's 168 bids and Venice models) and prevented transient Base RPC 429 errors during background refresh from overwriting active sessions in the pool.
- **UI polish: Obsidian P2P Gateway appliance.** Refined obsidian palette with subtle inner sheen and ambient emerald top glow, added a Dashboard Gateway Status Bar with 1-click Copy for OpenAI and Anthropic endpoints, unified single-container chat composer, replaced raw emojis with clean SVG icons, and smoothed Sessions and Model Bids surfaces.

## v0.34.0 (2026-12-17)

- **OSS release & public dependency graph.** Built cleanly from public crates.io dependencies (`cargo build --release --locked`). Removed optional proprietary receipt signing, unused remote telemetry hooks, and Cloudflare/Wrangler UI vestiges. Added Vitest to CI (`ui` job).
- **Updated Morpheus model catalog (live Base mainnet sync).** Synced `model-catalog/catalogs/morpheus-models.json` (74 active models, 10 hidden historical entries), the Model Guide, default starter plan, and stock stake templates with current Base mainnet bids (`deepseek-v4-flash`, `deepseek-v4-pro`, `glm-5.3`, `glm-5.2`, `Gemma-4-31b`, `Kimi K3`, `kimi-k2.7-code`, `MiniMax-M2.7`, `text-embedding-bge-m3`, and active frontier routed models).
- **UI refresh.** Removed `Alpha` badges and alpha-testing copy; adopted a crisp 3px-anchored border-radius scale, restored `IBM Plex Mono` typography with `tabular-nums`, added local stale-tab reload detection (`UpdateNotice`), and smoothed cards, modals, forms, dashboard surfaces, sidebar navigation, and chat UI.
- **Deployment documentation.** Added `docs/runbooks/deploying.md` covering Fly.io (`fly.toml`), Docker Compose + Caddy TLS, Linux `systemd`, Nginx SSE streaming proxies, and private VPC firewall/egress rules.
- **Security & hardening.** Browse mode signs with a fresh ephemeral key per process; Docker runtime drops privileges to UID `10001`; health routes report `~/.pistachio/config.toml` and handle empty `cache_url` cleanly.

## v0.33.0 (2026-12-02)
- **Security.** The admin doors that move the wallet refuse a cross-site write. Pistachio listens on localhost, and any web page the person visited could send a form or `fetch` POST there to set or clear the wallet key, open or close sessions, withdraw stakes or start the plan loop. Each of these doors now needs the `X-Pistachio-CSRF` header and refuses (403) a browser `Origin` that is not the dashboard's own origin or a `Sec-Fetch-Site` other than `same-origin` or `none`:
  - `POST /admin/api/setup/private-key`, `POST /admin/api/setup/clear-wallet`;
  - every write to `/admin/api/sessions` and `/admin/api/sessions/*`, and `POST /admin/api/operations/reclaim`;
  - `POST /admin/api/wallet/withdraw-stakes`;
  - every write to `/admin/api/plan` and `/admin/api/plan/*`, and `POST /admin/api/templates/:id/activate`, which also starts the plan loop.

  The token is 32 random bytes made when the server starts. It lives only in memory and is read from `GET /admin/api/csrf`, which answers the dashboard's own origin only and sends no CORS header. The dashboard sends it on every admin write; the plan loop sends it on its own calls. Code: `src/csrf_token.rs`, `src/serve/csrf.rs`, `ui/src/api/client/csrf.ts`.
- **Security.** Error mode (the wallet is set but the client failed to load) bound `0.0.0.0` with no auth gate and answered CORS for any origin, while it serves the set-key and clear-wallet doors. It now binds `127.0.0.1` unless `GATEWAY_REQUIRE_AUTH` is on, installs the gate when it is, and answers CORS for the localhost allow-list only (`src/serve/error_mode.rs`).
- **Breaking, for scripts.** A script that writes to these doors must read the token from `GET /admin/api/csrf` and send it as `X-Pistachio-CSRF`, or send a valid gateway key as `Authorization: Bearer`. The token changes on each restart. Reads (`GET`), the inference plane (`/inference/*`) and the other admin doors are unchanged. Hence the minor bump.

## v0.32.2 (2026-12-02)
- **Security.** The chat's raw Request and Response tabs render a provider's response as text. `SyntaxHighlightedJson` (`ui/src/pages/chat/ChatMessageParts.tsx`) wrote `JSON.stringify` output through `dangerouslySetInnerHTML` without escaping `<` and `>`, so a completion holding `<img src=x onerror=...>` ran script on the dashboard origin, which also serves the wallet and the admin API, when the user opened the Response tab. It now escapes `&`, `<` and `>` before highlighting, as the API Playground already did. Builds before v0.32.2 keep the bug; rebuild the embedded UI.

## v0.32.1 (2026-09-30)
- **Security.** `pistachio serve` installs the gateway auth gate whenever `GATEWAY_REQUIRE_AUTH=true`. Earlier builds also required `GATEWAY_INSTANCE` to be set to something other than `demo`; a self-hoster who set `GATEWAY_REQUIRE_AUTH=true` and `GATEWAY_API_KEY` without `GATEWAY_INSTANCE` had the admin and inference plane open on 0.0.0.0. `GATEWAY_INSTANCE` is a display label only (`src/serve/middleware.rs`, `auth_gate_enabled`).

## v0.32.0 (2026-08-20)
- **Feature.** Streaming TCP reads are the inference transport: the provider streams, each chunk is decrypted under rolling deadlines (90s to first chunk, 120s mid-stream inactivity, 900s ceiling), and non-streaming callers get the reassembled response in the same shape as before. Removes the 120s whole-response timeout on long generations. Fallback to the buffered path on any streaming failure; kill switch PISTACHIO_STREAM_READS=0.
- **Feature.** Token-live SSE for stream:true callers, with the _pistachio metadata event carrying real usage at stream end.
- **Feature.** RPC endpoint failure diagnosis (diagnosis + hint + last_error) on the rpc health endpoint.
- **Fix.** Outer request guards raised from 120s to a 960s backstop, tunable via PISTACHIO_REQUEST_TIMEOUT_SECS.
