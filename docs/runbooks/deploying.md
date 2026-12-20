# Deploying Pistachio (Fly.io, Docker, VPS & Private VPC)

Pistachio ships as a single Rust binary with an embedded React dashboard and a hardened multi-stage [`Dockerfile`](../../Dockerfile). You can run it on **Fly.io**, any **Docker / Docker Compose** host, or a **Linux VPS / cloud VM inside a private VPC** (AWS, GCP, Hetzner, DigitalOcean, etc.).

---

## Before you deploy (5 load-bearing rules)

1. **Set `GATEWAY_REQUIRE_AUTH=true` for any networked deployment.**
   By design (`src/serve/normal.rs`), Pistachio binds **`127.0.0.1:19377`** whenever `GATEWAY_REQUIRE_AUTH` is off so an unauthenticated wallet server is never exposed to a network. Setting `GATEWAY_REQUIRE_AUTH=true` installs the Bearer/cookie auth gate and binds **`0.0.0.0:19377`** so Fly, Docker port forwarding, and reverse proxies can reach it.
   Generate a gateway key with `openssl rand -hex 12` and prefix it with `pst_` (e.g., `pst_a1b2c3d4e5f60718293a4b5c`), then set `GATEWAY_API_KEY`.
2. **Run exactly 1 instance per wallet.**
   Pistachio keeps local SQLite state (sessions, API keys, telemetry) and submits on-chain transactions from one Base EOA. Running two instances with the same `PISTACHIO_PRIVATE_KEY` will collide on EVM nonces and split SQLite state. To scale horizontally, give each instance its own wallet and persistent volume.
3. **Mount a persistent volume at `/home/pistachio/.pistachio`.**
   The container runs as unprivileged user `pistachio` (UID/GID `10001`). `scripts/docker-entrypoint.sh` starts as root only long enough to `chown` `/home/pistachio/.pistachio` to `10001:10001`, then permanently drops privileges with `setpriv`.
4. **Use `GET /inference/ping` for liveness health checks.**
   `/inference/ping` is lock-free and never calls RPC, so orchestrators will not kill the container during heavy chain refreshes. Use `/inference/health` for human/observability dashboards.
5. **Configure a private Base RPC (`BASE_RPC_URLS`).**
   Built-in public Base RPCs work for testing, but rate-limit (`429`) under real load. Point `BASE_RPC_URLS` at a dedicated endpoint (Alchemy, QuickNode, Infura, or your own Base node).

### Environment reference

| Variable | Required in prod | Default | Purpose |
|---|:---:|---|---|
| `PISTACHIO_PRIVATE_KEY` | Yes | — | `0x`-prefixed Base wallet private key funded with MOR + ETH for gas |
| `BASE_RPC_URLS` | Recommended | Public pool | Comma-separated Base mainnet RPC URLs (tried first before public failover) |
| `GATEWAY_REQUIRE_AUTH` | Yes | `false` | Set `true` to enable auth gate and bind `0.0.0.0` |
| `GATEWAY_API_KEY` | Yes (with auth) | — | Primary API key (`pst_` + 24 hex chars) for `/inference/*` and `/admin/*` |
| `GATEWAY_MODE` | Optional | unset | Set `true` to display gateway badge/banner and hide local-only setup prompts |
| `GATEWAY_INSTANCE` | Optional | `gateway` | Display label shown in health/UI (e.g. `prod`, `demo`); does not affect auth |
| `GATEWAY_DEMO_MODE` | Optional | `false` | Set `true` for a public OSS showcase: serves a static landing page at `/` with "Enter App" → `/inference`, read-only dashboard, and IP-rate-limited demo chat while blocking all wallet/staking writes behind `GATEWAY_API_KEY` |
| `GATEWAY_DEMO_RPM` | Optional | `10` | Per-IP requests/minute limit for unauthenticated demo chat when `GATEWAY_DEMO_MODE=true` |
| `PISTACHIO_MAX_LANES_PER_PROVIDER` | Optional | `8` | Max active lanes auto-selected on any single provider before spilling across other live providers |
| `PISTACHIO_PORT` | Optional | `19377` | HTTP listen port |
| `PISTACHIO_REQUEST_TIMEOUT_SECS` | Optional | `960` | Outer HTTP request backstop for long streaming generations |

---

## Option 1: Fly.io

Fly.io is the fastest path to a managed HTTPS gateway with persistent volume storage and full outbound TCP egress to Morpheus providers.

### 1. Create `fly.toml`

Save this in the repository root (pick a unique `app` name and your preferred `primary_region`):

```toml
app = "my-pistachio-gateway"
primary_region = "iad"

[build]
  dockerfile = "Dockerfile"

[env]
  PISTACHIO_PORT = "19377"
  GATEWAY_MODE = "true"
  GATEWAY_REQUIRE_AUTH = "true"
  GATEWAY_INSTANCE = "prod"

[[mounts]]
  source = "pistachio_data"
  destination = "/home/pistachio/.pistachio"
  initial_size = "1gb"

[http_service]
  internal_port = 19377
  force_https = true
  auto_stop_machines = "off"
  auto_start_machines = true
  min_machines_running = 1

  [http_service.concurrency]
    type = "requests"
    soft_limit = 64
    hard_limit = 128

  [[http_service.checks]]
    grace_period = "30s"
    interval = "15s"
    method = "GET"
    timeout = "5s"
    path = "/inference/ping"

[[vm]]
  memory = "1gb"
  cpu_kind = "shared"
  cpus = 1
```

> **Why `auto_stop_machines = "off"`?** Pistachio maintains active on-chain staking sessions, auto-reclaim timers, and live TCP provider pools in memory. Keeping 1 machine running avoids cold-start session sync delays.

### 2. Provision the app, volume, and secrets

```bash
fly apps create my-pistachio-gateway

# Create a single persistent volume (1 machine = 1 wallet)
fly volumes create pistachio_data --region iad --size 1

# Generate a gateway API key
GATEWAY_KEY="pst_$(openssl rand -hex 12)"
echo "Save this key: $GATEWAY_KEY"

# Set secrets (never commit these to fly.toml)
fly secrets set \
  PISTACHIO_PRIVATE_KEY="0xYOUR_BASE_WALLET_PRIVATE_KEY" \
  BASE_RPC_URLS="https://base-mainnet.g.alchemy.com/v2/YOUR_KEY" \
  GATEWAY_API_KEY="$GATEWAY_KEY"
```

### 3. Deploy and verify

```bash
fly deploy --ha=false --strategy immediate
```

Passing `--ha=false --strategy immediate` guarantees Fly runs **1 machine** at a time (never two rolling replicas sharing one wallet/volume). Verify it came up cleanly:

```bash
fly status
fly logs --no-tail

# Liveness check (public)
curl -sf https://my-pistachio-gateway.fly.dev/inference/ping

# Authenticated inference test
curl -sf https://my-pistachio-gateway.fly.dev/inference/v1/models \
  -H "Authorization: Bearer $GATEWAY_KEY"
```

Open `https://my-pistachio-gateway.fly.dev` in your browser and sign in with `$GATEWAY_KEY` to access the dashboard.

---

## Option 2: Docker & Docker Compose (with Automatic HTTPS)

For any Linux server with Docker installed, run Pistachio behind **Caddy** for automatic Let's Encrypt TLS and zero-buffering SSE streaming.

### 1. Create `.env` (mode `0600`, never committed)

```bash
cat <<'EOF' > .env
PISTACHIO_PRIVATE_KEY=0xYOUR_BASE_WALLET_PRIVATE_KEY
BASE_RPC_URLS=https://base-mainnet.g.alchemy.com/v2/YOUR_KEY
GATEWAY_API_KEY=pst_YOUR_24_HEX_CHAR_KEY
PISTACHIO_DOMAIN=ai.example.com
EOF
chmod 600 .env
```

### 2. Create `docker-compose.yml`

```yaml
services:
  pistachio:
    build: .
    restart: unless-stopped
    env_file: .env
    environment:
      PISTACHIO_PORT: "19377"
      GATEWAY_MODE: "true"
      GATEWAY_REQUIRE_AUTH: "true"
      GATEWAY_INSTANCE: "prod"
    volumes:
      - pistachio_data:/home/pistachio/.pistachio
    expose:
      - "19377"
    healthcheck:
      test: ["CMD-SHELL", "curl -sf http://127.0.0.1:19377/inference/ping || exit 1"]
      interval: 15s
      timeout: 5s
      retries: 3
      start_period: 20s

  caddy:
    image: caddy:2-alpine
    restart: unless-stopped
    depends_on:
      - pistachio
    ports:
      - "80:80"
      - "443:443"
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      - caddy_data:/data
      - caddy_config:/config
    environment:
      PISTACHIO_DOMAIN: ${PISTACHIO_DOMAIN}

volumes:
  pistachio_data:
  caddy_data:
  caddy_config:
```

### 3. Create `Caddyfile`

```caddyfile
{$PISTACHIO_DOMAIN} {
    reverse_proxy pistachio:19377 {
        # Flush SSE inference tokens immediately without buffering
        flush_interval -1
        transport http {
            read_timeout 960s
            write_timeout 960s
        }
    }
}
```

### 4. Start it

```bash
docker compose up -d --build
docker compose logs -f pistachio
```

> **Local-only Docker (no reverse proxy)?** Publish only on loopback (`ports: ["127.0.0.1:19377:19377"]`) and keep `GATEWAY_REQUIRE_AUTH=true` so Docker's bridge can reach the container while preventing LAN/public exposure.

---

## Option 3: VPS or Private VPC (AWS EC2, GCP, Hetzner, DigitalOcean)

Inside a **private VPC** (or a single Linux VM), you can deploy either via the Docker Compose setup above or directly as a native `systemd` service with zero container overhead.

### VPC / Firewall Rules

| Direction | Port / Protocol | Target | Why |
|---|---|---|---|
| **Inbound** | `443/tcp` (or private `19377/tcp`) | Load balancer / Tailscale / VPC CIDR | Client API & dashboard access |
| **Outbound** | `443/tcp` | Base RPC provider (`BASE_RPC_URLS`) | On-chain reads & staking transactions |
| **Outbound** | High TCP ports (e.g. `3333/tcp` and provider-advertised ports) | `0.0.0.0/0` | Direct MOR-RPC TCP connections to Morpheus inference providers |

> **VPC egress gotcha:** Morpheus inference providers advertise their own host/IP and TCP port on-chain (commonly `:3333`, though providers may choose other ports). If your VPC uses restrictive egress ACLs or a NAT gateway that blocks non-443 TCP, MOR-RPC connections will time out. Allow outbound TCP to provider ports from the Pistachio subnet.

### Private-only access (zero public exposure)

If only your team or internal services need Pistachio:
- Place the VM in a **private VPC subnet** (no public IPv4; outbound internet via NAT Gateway) and reach it over **Tailscale**, **WireGuard**, or an **internal ALB/NLB**.
- Keep `GATEWAY_REQUIRE_AUTH=true` and `GATEWAY_API_KEY` set so internal callers authenticate with `Authorization: Bearer <key>`.

### Native `systemd` service (Ubuntu / Debian)

```bash
# 1. Create a dedicated system user
sudo useradd --system --home-dir /var/lib/pistachio --create-home --shell /usr/sbin/nologin pistachio

# 2. Install the compiled binary (built with ui/dist/ embedded)
sudo install -m 0755 target/release/pistachio /usr/local/bin/pistachio

# 3. Store secrets root-readable / pistachio-readable only
sudo install -d -o pistachio -g pistachio -m 0700 /etc/pistachio
sudo tee /etc/pistachio/pistachio.env >/dev/null <<'EOF'
PISTACHIO_PRIVATE_KEY=0xYOUR_BASE_WALLET_PRIVATE_KEY
BASE_RPC_URLS=https://base-mainnet.g.alchemy.com/v2/YOUR_KEY
GATEWAY_MODE=true
GATEWAY_REQUIRE_AUTH=true
GATEWAY_API_KEY=pst_YOUR_24_HEX_CHAR_KEY
GATEWAY_INSTANCE=prod
PISTACHIO_PORT=19377
EOF
sudo chown pistachio:pistachio /etc/pistachio/pistachio.env
sudo chmod 0600 /etc/pistachio/pistachio.env

# 4. Create the systemd unit
sudo tee /etc/systemd/system/pistachio.service >/dev/null <<'EOF'
[Unit]
Description=Pistachio Morpheus Inference Gateway
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=pistachio
Group=pistachio
Environment=HOME=/var/lib/pistachio
EnvironmentFile=/etc/pistachio/pistachio.env
WorkingDirectory=/var/lib/pistachio
ExecStart=/usr/local/bin/pistachio serve
Restart=always
RestartSec=3
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ReadWritePaths=/var/lib/pistachio

[Install]
WantedBy=multi-user.target
EOF

sudo systemctl daemon-reload
sudo systemctl enable --now pistachio
sudo journalctl -u pistachio -f
```

### Nginx Reverse Proxy Snippet (if using Nginx instead of Caddy)

Make sure buffering is disabled and timeouts match Pistachio's 960s streaming ceiling:

```nginx
location / {
    proxy_pass http://127.0.0.1:19377;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto $scheme;

    # Required for token-live SSE streaming & WebSockets
    proxy_buffering off;
    proxy_cache off;
    proxy_set_header Connection "";
    chunked_transfer_encoding on;
    proxy_read_timeout 960s;
    proxy_send_timeout 960s;
}
```

---

## Connecting Clients to Your Deployed Gateway

```bash
# OpenAI-compatible SDKs / curl
curl https://ai.example.com/inference/v1/chat/completions \
  -H "Authorization: Bearer $GATEWAY_KEY" \
  -H "Content-Type: application/json" \
  -d '{"model":"llama-3.3-70b","messages":[{"role":"user","content":"Hello"}],"stream":true}'

# Anthropic-compatible (Claude Code, Anthropic SDKs)
export ANTHROPIC_BASE_URL="https://ai.example.com/inference"
export ANTHROPIC_API_KEY="$GATEWAY_KEY"
```

---

## Operations & Security Checklist

- **Backups:** Back up `/home/pistachio/.pistachio` (Docker/Fly) or `/var/lib/pistachio/.pistachio` (`systemd`). On-chain sessions and balances always live on Base, so even a wiped disk recovers chain state—what lives locally is your API key store (`keys.db`), session metadata, and telemetry history.
- **Upgrades:** Pull the new commit, rebuild the image/binary (building `ui/dist/` before `cargo build --release`), and restart the single instance. Active on-chain sessions survive restarts.
- **Key rotation:** Update `GATEWAY_API_KEY` (via `fly secrets set` or `/etc/pistachio/pistachio.env`) and restart, or manage per-client keys inside the dashboard's **API Keys** page.
- **TLS everywhere:** Never send `GATEWAY_API_KEY` over plain HTTP on a public network. Always terminate TLS at Fly, Caddy, Nginx, or your VPC load balancer.
- **Dedicated wallet:** Use a dedicated hot wallet funded only with the MOR and ETH needed for staking sessions and gas. See [threat-model.md](../security/threat-model.md) for the full security boundary.

---

## Troubleshooting

| Symptom | Likely Cause & Fix |
|---|---|
| Fly / Docker health check gets `connection refused` | `GATEWAY_REQUIRE_AUTH` is not `true`, so Pistachio bound `127.0.0.1`. Set `GATEWAY_REQUIRE_AUTH=true` and `GATEWAY_API_KEY`. |
| Streaming responses arrive all at once or time out at 60s | Reverse proxy is buffering SSE or timing out early. Set `flush_interval -1` (Caddy) or `proxy_buffering off; proxy_read_timeout 960s;` (Nginx). |
| `Permission denied` on SQLite database at boot | Volume mount is owned by root and container didn't run the default entrypoint. Keep `scripts/docker-entrypoint.sh` or `chown -R 10001:10001` the mount. |
| Provider probes fail inside a VPC | Outbound TCP to provider ports (e.g. `:3333`) is blocked by VPC security group or firewall. Open outbound TCP egress. |
| Nonce too low / replacement transaction errors | Two instances are sharing one `PISTACHIO_PRIVATE_KEY`. Scale down to 1 replica (`fly scale count 1`). |
