# Staking Economics, Rebalancing & Live Mainnet Benchmarks

Pistachio is both a **Morpheus P2P client** and a **local OpenAI / Anthropic AI gateway**. Instead of paying per-token API bills, you lock **MOR** as refundable collateral on Base mainnet to open dedicated concurrent inference lanes directly to Morpheus compute providers.

This guide explains the exact on-chain staking math, how to avoid the 24-hour dispute lock, how to run **20+ concurrent lanes with continuous Auto-Staker rebalancing**, and what we verified live on Base mainnet across **Qwen, DeepSeek, and GLM**.

---

## 1. The On-Chain Staking Formula & Avoiding the 24h Lock

Every Morpheus session lock converts your staked `MOR` into session duration using the provider's bid rate (`price_mor_per_day`) and the protocol stipend factor (`0.00315`):

```
duration_seconds = (stake_mor * 0.00315 * 86400) / price_mor_per_day
stake_needed_mor = (target_seconds * price_mor_per_day) / (0.00315 * 86400)
```

Two rules govern capital efficiency:

1. **1 Session = 1 Concurrent Lane.** For parallel agent swarms or multi-user gateways, open 20 smaller lanes (`~5 MOR` each) instead of 1 giant lane.
2. **How the ~24h hold & smooth Auto-Reclaim / Auto-Withdraw work.** On Base mainnet's Morpheus Diamond (`0x6aBE1d282f72B474E54527D93b979A4f64d3030a`), closing **any** session — even after natural expiry with a provider-signed `session.report` (non-dispute close) — routes returned MOR into the protocol's ~24-hour `getUserStakesOnHold` (`LOCKED`) bucket before `withdrawUserStakes` sweeps it back to your liquid wallet. Never pull back active sessions early (which wastes compute time and starts the hold immediately). Pistachio's background **Auto-Reclaim** settles expired sessions cleanly with provider-signed reports AND automatically calls `withdrawUserStakes` whenever unlocked MOR is available — even when Auto-Staker is off. Plan lane durations for multi-hour utility (`4h–24h`) or keep a rolling ~2x MOR float so yesterday's unlocked stakes sweep back as today's lanes expire.

---

## 2. Live Base Mainnet Provider Comparison (`Qwen` / `DeepSeek` / `GLM`)

> *Note: All provider bid rates, uptime notes, and benchmark results in this guide reflect live Base mainnet testing **at the time of this writing (December 2026)** and may change over time as providers update bids or capacity. Check live bids on [MorScan](https://morscan.io).*

Bid rates vary by **>1,000x** across Base mainnet providers:

| Model & Verified Provider | Live Rate | 10-Min Min Stake | 30-Min Lane Stake | 20 Lanes × 30 Min | Verified Context |
|---|---:|---:|---:|---:|---|
| **`deepseek-v4-flash`** (`bartly.eth64.de:56432`) | `0.1438 MOR/d` | `0.32 MOR` | **`0.95 MOR`** | **`~19 MOR`** | **`105,084` tok** (100% `S/M/E` in `6.38s`) |
| **`deepseek-v4-flash`** (`145.63.140.23:3333`) | `0.3190 MOR/d` | `0.70 MOR` | **`2.11 MOR`** | **`~42 MOR`** | Fast short/medium context (2nd provider) |
| **`GLM 5.3 Flash`** (`bartly.eth64.de:56432`) | `0.4783 MOR/d` | `1.05 MOR` | **`3.16 MOR`** | **`~63 MOR`** | **`119,575` tok** (100% `S/M/E` in `7.98s`) |
| **`Qwen 3 Coder 30B`** (`5.161.177.217:3333`) | `0.9600 MOR/d` | `2.12 MOR` | **`6.35 MOR`** | **`~127 MOR`** | **`143,078` tok** (100% `S/M/E` in `17.9s`) |
| **`glm-5.2`** (`bartly.eth64.de:56432`) | `1.3052 MOR/d` | `2.88 MOR` | **`8.63 MOR`** | **`~173 MOR`** | **`119,622` tok** (100% `S/M/E` in `8.50s`) |
| **`qwen3-next-80b`** (`5.161.177.217:3333`) | `3.7057 MOR/d` | `8.17 MOR` | **`24.51 MOR`** | `~490 MOR` | **`143,078` tok** (100% `S/M/E` in **`5.27s`**) |
| **`router.mordiem.com`** (168 bids) | `864.0 MOR/d` | `1,905 MOR` | `5,714 MOR` | `114,286 MOR` | Whale/treasury tier only (`952 MOR` min for 5m) |

> **Image & Video Models Status:** Across all 46 active Base mainnet providers (621 bids), there are currently **0 active text-to-image (`flux`/`sdxl`/`dall-e`) bids**; Mordiem lists `Muse Video 2` bids at `0.0864 MOR/day` but rejects low-stake `session.request` handshakes with an empty response. Pistachio's inference plane focuses on OpenAI (`/inference/v1/chat/completions`) and Anthropic (`/inference/v1/messages`) LLM streaming.

---

## 3. Curated OSS Auto-Staker Plans (`v1.0.0`)

Pistachio ships with **3 curated, live-verified stock plans** built exclusively around the highest-uptime, best-tested Base mainnet providers and models (custom user plans are always preserved):

1. **`Rob's Playbook`** (`rob-mix`, default primary plan) — Percentage mode at `3 MOR/lane`: `deepseek-v4-flash` (50%, anchored on `bartly.eth64.de` — #1 active MorScan provider with 135+ days uptime and 0% errors across live soak tests), `GLM 5.3 Flash` (30%, `119K` verified context), and `Qwen 3 Coder 30B` (20%, `143K` verified context). Works cleanly from modest `15–35 MOR` wallets all the way up to `100+ MOR` fleets.
2. **`DeepSeek V4 Flash Starter (2×3 MOR)`** (`starter-deepseek`) — Fixed `2 × 3 MOR` (`~1.5h/lane`) on `deepseek-v4-flash` (`bartly.eth64.de`). Exact low-MOR setup verified live in continuous production deployments for instant chat & API readiness with minimal capital.
3. **`Frontier Swarm (16×5 MOR)`** (`swarm-16x5`) — Fixed `16 × 5 MOR` lanes (`80 MOR` active + rolling float): `deepseek-v4-flash` ×8 (matching `bartly.eth64.de`'s exact `8/8` clean single-provider concurrency HWM), `GLM 5.3 Flash` ×4, and `Qwen 3 Coder 30B` ×4.

> **Why `qwen3-next-80b` is no longer in the default plans:** While `qwen3-next-80b` posted impressive peak speed (`622ms` TTFT), its primary low-cost Base mainnet host went intermittently offline during soak testing. We removed it from stock recommendations so out-of-the-box plans never stall on dead bids; you can always add any live marketplace model to a custom plan in the dashboard.

---

## 4. Live Base Mainnet Streaming & 100K–143K Token Benchmarks

All tests ran end-to-end through Pistachio's live gateway (`http://localhost:19377`) on Base mainnet using a non-repetitive telemetry log corpus with **3 unique audit needles (`START`, `MID`, `END`)**:

| Model (Provider) | Small OpenAI SSE (TTFT / Total) | Small Anthropic SSE | Large-Context Streaming (`415K–420K` chars) | Actual Prompt Tokens | Recall (`S/M/E`) |
|---|---|---|---|---:|:---:|
| **`qwen3-next-80b`** (`5.161.177.217`) | **`622ms` / `691ms`** | **`311ms`** | **`4.58s` TTFT / `5.27s` total** | **`143,078`** | **100% (3/3)** |
| **`Qwen 3 Coder 30B`** (`5.161.177.217`) | `765ms` / `1,013ms` | `719ms` | `17.88s` TTFT / `17.90s` total | **`143,078`** | **100% (3/3)** |
| **`GLM 5.3 Flash`** (`bartly.eth64.de`) | `2,833ms` / `2,833ms` | `2,453ms` | **`7.98s` total** | **`119,575`** | **100% (3/3)** |
| **`glm-5.2`** (`bartly.eth64.de`) | `2,783ms` / `5,403ms` | `4,324ms` | **`7.18s` TTFT / `8.50s` total** | **`119,622`** | **100% (3/3)** |
| **`deepseek-v4-flash`** (`bartly.eth64.de`) | `4,128ms` / `4,249ms` | `3,628ms` | `6.38s` non-stream / `7.68s` TTFT OpenAI SSE / `6.46s` Anth SSE | **`105,084`** | **100% (3/3)** |

---

## 5. Single-Provider High-Water Marks (10-Lane Stress Test on `bartly.eth64.de`)

Measured live on Base mainnet (`deepseek-v4-flash`, 10 staked lanes × `0.45 MOR` = `4.50 MOR` total):

### Concurrency & Aggregate Throughput Ramp

| Simultaneous Requests | Pass Rate | Fast-Rejected (Lane Cap) | Provider `no capacity` | Wall Time | TTFT p50 / p95 | Aggregate Throughput |
|---:|:---:|---:|---:|---:|---:|---:|
| `1` | `1 / 1` (100%) | `0` | `0` | `3.64s` | `1.88s` / `1.88s` | `101.7 tok/s` (`0.27 req/s`) |
| `2` | `2 / 2` (100%) | `0` | `0` | `4.23s` | `2.57s` / `2.57s` | `141.3 tok/s` (`0.47 req/s`) |
| `4` | `4 / 4` (100%) | `0` | `0` | `4.63s` | `2.69s` / `2.72s` | `289.6 tok/s` (`0.86 req/s`) |
| `6` | `6 / 6` (100%) | `0` | `0` | `5.24s` | `2.50s` / `3.54s` | `374.8 tok/s` (`1.14 req/s`) |
| **`8` (100% Clean HWM)** | **`8 / 8` (100%)** | `0` | `0` | **`6.82s`** | **`2.33s` / `4.99s`** | **`382.0 tok/s`** (`1.17 req/s`) |
| **`10` (Peak Throughput HWM)** | `8 / 10` | `0` | `2` | **`5.93s`** | **`2.34s` / `4.37s`** | **`439.4 tok/s`** (`1.35 req/s`) |
| `14` (Overflow) | `8 / 14` | `4` (`429/503`) | `2` | `7.27s` | `2.56s` / `5.65s` | `352.4 tok/s` (`1.10 req/s`) |

> **Provider Slot Cap Insight:** `bartly.eth64.de` enforces **8 simultaneous backend slots** (`502 RPC error: no capacity` on slots 9–10). For 16–20+ clean concurrent lanes with zero `502`s, cap each individual provider at `≤ 8` lanes and spread lanes across 2–3 providers (`bartly.eth64.de`, `5.161.177.217`, `145.63.140.23`).

### Output Response Length & Single-Lane Streaming Speed HWM

| `max_tokens` | Status | TTFT | Total Time | Generated Tokens | Output Size | Sustained Speed |
|---:|:---:|---:|---:|---:|---:|---:|
| `512` | OK | `3.71s` | `6.60s` | `598` | `2,394` chars | `90.7 tok/s` |
| `1,500` | OK | `2.10s` | `10.39s` | `1,614` | `6,459` chars | `155.4 tok/s` |
| `3,000` | OK | `2.55s` | `18.48s` | `3,006` | `12,025` chars | `162.7 tok/s` |
| **`5,000` (Output HWM)** | **OK** | **`2.42s`** | **`28.82s`** | **`4,937`** | **`19,729` chars** (`15,786` content + `3,943` reasoning) | **`171.3 tok/s`** |

### Context Size High-Water Marks

- **`deepseek-v4-flash`** (`bartly.eth64.de`): **Passed `420,231 chars` (`410 KB`, `105,057` est tokens) in `8.12s` (`7.68s` TTFT) with 100% `S/M/E` recall**; rejected at `480,231 chars` (~`132K` BPE tokens — exact `128K` context boundary).
- **`GLM 5.3 Flash` / `glm-5.2`** (`bartly.eth64.de`): **Passed `119,575–119,622` actual prompt tokens in `7.98s–8.50s` with 100% `S/M/E` recall.**
- **`qwen3-next-80b` / `Qwen 3 Coder 30B`** (`5.161.177.217`): **Passed `143,078` actual prompt tokens in `5.27s` (`4.58s` TTFT) with 100% `S/M/E` recall.**

