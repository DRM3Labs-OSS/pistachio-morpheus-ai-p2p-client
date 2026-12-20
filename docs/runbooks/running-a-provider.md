# Running a Morpheus Provider Node (OpenAI API Proxy)

Pistachio includes a built-in **Morpheus Provider node** (`pistachio provider`) that
speaks the native Morpheus MOR-RPC TCP protocol (`session.request`, `session.prompt`,
`session.report`, `network.ping`) with secp256k1 ECDSA authentication and
go-ethereum ECIES encryption, and **proxies inference requests to any
OpenAI-compatible `/v1/chat/completions` API**.

That means you can supply compute onto the Morpheus Base mainnet marketplace
backed by:

- **OpenAI** (`https://api.openai.com/v1`)
- **OpenRouter** (`https://openrouter.ai/api/v1`) — live-verified end-to-end for both text streaming and multimodal image generation (`modalities: ["image", "text"]`, 64 MB ECIES TCP framing, inline UI rendering)
- **Together / Fireworks / Groq / DeepInfra**
- **Self-hosted local or GPU servers** (`vLLM`, `Ollama`, `LM Studio`, `llama.cpp`)
- **Another Pistachio gateway** (`http://<gateway>:19377/v1`)

## Architecture

```
Morpheus Consumer (Pistachio or Go proxy-router)
  │
  │  Raw TCP (:3333) — MOR-RPC JSON-RPC
  │  • Signed with consumer's secp256k1 wallet (Go-compat ECDSA)
  │  • Encrypted end-to-end with go-ethereum ECIES (AES-128-CTR + HMAC-SHA256)
  ▼
pistachio provider serve
  ├── Verifies consumer signature & timestamp skew
  ├── Verifies active session on Base Diamond (via zero-cost free RPC pool)
  ├── Enforces max_concurrent capacity gate ("no capacity" when full)
  ├── Decrypts prompt, rewrites `model` -> `upstream_model`
  ├── Streams SSE / buffered completion from upstream OpenAI API
  ├── ECIES-encrypts every chunk back to consumer's public key
  └── Signs 224-byte Base Diamond `session.report` receipts (TTFT / TPS / tokens)
  │
  │  HTTPS POST /v1/chat/completions (Bearer auth + optional extra headers)
  ▼
Upstream OpenAI-Compatible API (OpenAI, OpenRouter, vLLM, Ollama, ...)
```

### Zero-Cost Base RPC Operation

`pistachio provider` automatically uses Pistachio's shared zero-cost Base
mainnet RPC fleet (10 verified public endpoints, capability-routed with
client-side `max_rps` spreading, Multicall3 batching, and read-through caching)
— **no Alchemy or paid RPC account required**.

If you run multiple processes on one machine (e.g. a provider node + CLI tools),
you can also run a single shared local cache proxy:

```bash
pistachio rpc-proxy --listen 127.0.0.1:8545
# Then set `rpc_url = "http://127.0.0.1:8545"` in provider.toml
```

---

## Prerequisites & Security

1. **Provider wallet on Base mainnet**
   - **Key Custody Law**: Back up your provider wallet private key in an
     encrypted offline/biometric vault **before** sending a single cent of ETH
     or MOR to it. Never commit private keys or API keys to git.
   - Needs a small amount of **ETH on Base** (gas for `providerRegister`,
     `postModelBid`, and `deleteModelBid`) and **MOR** for the provider minimum
     stake on Base Diamond (`0x6aBE1d282f72B474E54527D93b979A4f64d3030a`).
2. **Upstream OpenAI-compatible endpoint + API key** (optional for local Ollama/vLLM).
3. **Publicly reachable TCP port** (default `:3333`) for mainnet consumers to
   connect to your `public_endpoint` (`your-node.example.com:3333`).
   - Keep `health_listen` (`127.0.0.1:3334`) bound to loopback or behind private
     monitoring only.

---

## 1. Initialize Configuration

Generate a starter `provider.toml`:

```bash
pistachio provider init --path provider.toml
```

Edit `provider.toml` to map your Morpheus model(s) to your upstream OpenAI API:

```toml
listen = "0.0.0.0:3333"
health_listen = "127.0.0.1:3334"
public_endpoint = "node.example.com:3333"
chain_id = 8453
max_concurrent = 16
verify_on_chain = true
timestamp_skew_secs = 300

private_key = "${PROVIDER_PRIVATE_KEY}"

[upstream]
base_url = "https://openrouter.ai/api/v1"
api_key = "${UPSTREAM_API_KEY}"
timeout_secs = 180

[upstream.extra_headers]
HTTP-Referer = "https://node.example.com"
X-Title = "My Morpheus Node"

[[models]]
bid_id = "0x..." # filled after `pistachio provider post-bid`
morpheus_model = "llama-3.3-70b"
upstream_model = "meta-llama/llama-3.3-70b-instruct"
price_mor_per_day = 0.5
```

Secrets use `${ENV_VAR}` expansion so `provider.toml` stays clean of raw keys:

```bash
export PROVIDER_PRIVATE_KEY="0x..."
export UPSTREAM_API_KEY="sk-..."
```

---

## 2. Test Locally (Zero Gas, Zero MOR)

Before staking anything on-chain, verify your full MOR-RPC TCP + ECIES +
upstream proxy path locally using `--skip-chain-verify`:

```bash
# Quick CLI mode (no config file needed)
PROVIDER_PRIVATE_KEY="0x..." \
UPSTREAM_API_KEY="sk-..." \
pistachio provider serve \
  --listen 127.0.0.1:3333 \
  --health-listen 127.0.0.1:3334 \
  --upstream-url https://api.openai.com/v1 \
  --upstream-model gpt-4o-mini \
  --morpheus-model llama-3.3-70b \
  --skip-chain-verify
```

Check live health and telemetry:

```bash
curl -s http://127.0.0.1:3334/health | jq
curl -s http://127.0.0.1:3334/status | jq
```

You can also run Pistachio's offline E2E integration suite to verify every wire
feature (ECDSA verification, Solidity `v=27/28` signatures, streaming SSE +
ECIES round-trip, cold-restart pubkey recovery, capacity gating, upstream error
propagation):

```bash
cargo test --test provider_node_e2e
```

---

## 3. On-Chain Onboarding (Base Mainnet)

Always inspect your read-only status first (zero gas):

```bash
pistachio provider status --config provider.toml
```

### Register your provider endpoint & stake

Preview with `--dry-run` first, then run live:

```bash
pistachio provider register \
  --endpoint node.example.com:3333 \
  --stake 100 \
  --config provider.toml \
  --dry-run

# When ready, drop --dry-run (approves MOR if needed and calls providerRegister):
pistachio provider register \
  --endpoint node.example.com:3333 \
  --stake 100 \
  --config provider.toml
```

### Post a model bid

`post-bid` converts `MOR/day` into Base Diamond's exact `wei/second` rate
(`price_per_second = round(mor_per_day * 1e18 / 86400)`):

```bash
pistachio provider post-bid \
  --model llama-3.3-70b \
  --price-per-day 0.5 \
  --config provider.toml \
  --dry-run

# Live:
pistachio provider post-bid \
  --model llama-3.3-70b \
  --price-per-day 0.5 \
  --config provider.toml
```

Copy the returned `bid_id` (or read it from `pistachio provider status`) into
your `[[models]]` entry in `provider.toml`, ensure `verify_on_chain = true`, and
start serving:

```bash
pistachio provider serve --config provider.toml
```

To retract a bid later:

```bash
pistachio provider delete-bid --bid-id 0x... --config provider.toml
```

---

## 4. Production Deployment Notes

- **Raw TCP passthrough**: Morpheus MOR-RPC uses raw TCP (not HTTP/TLS).
  - On **Linux VPS**: open TCP `3333` in `ufw`/security group and run
    `pistachio provider serve --config /etc/pistachio/provider.toml` under
    `systemd`. Keep `health_listen = "127.0.0.1:3334"` local.
  - On **Fly.io**: expose a raw `[[services]]` TCP service with
    `internal_port = 3333`, `protocol = "tcp"`, and **no** `http` or `tls`
    handlers on port `3333`.
- **Cold restarts are session-safe**: Even if your provider restarts mid-session
  before seeing a client's `session.request`, `pistachio provider` recovers the
  consumer's 65-byte secp256k1 public key directly from their `session.prompt`
  ECDSA signature, re-verifies the session on Base Diamond, and continues
  ECIES-encrypting responses seamlessly.
- **Pricing & margins**: Morpheus sessions pay per second of wall-clock session
  time (`price_per_second * duration`), whereas upstream OpenAI APIs bill per
  token. Size `max_concurrent` and `price_mor_per_day` conservatively so worst-case
  continuous token generation stays profitable against your upstream token cost.
