# Morpheus SDK Web UI

React frontend for the Rust SDK. Connects to the SDK HTTP API on port 19377.

## Quick Start

```bash
# Install dependencies
npm install

# Start dev server (SDK must be running on port 19377)
npm run dev

# Build for production
npm run build
```

## Requirements

The SDK server must be running:

```bash
# In the repo root
./target/release/pistachio serve
# Now the API is available on http://localhost:19377
```

Then start the UI:

```bash
cd ui
npm run dev
# UI available on http://localhost:3031
```

## Pages

| Page | Path | Purpose |
|------|------|---------|
| Dashboard | `/` | SDK status, wallet, model overview |
| Chat | `/chat` | Interactive chat with models |
| Models | `/models` | Catalog browser with filters |
| Sessions | `/sessions` | Staked sessions per model |
| Load Test | `/load-test` | Concurrent load testing |
| Traces | `/traces` | Request logs, latency |
| Wallet | `/wallet` | MOR/ETH balances |

## Configuration

The UI proxies API calls through Vite to the SDK on port 19377. See `vite.config.ts`.

## Admin writes carry a token

The server refuses a write to the doors that move the wallet (wallet key,
sessions, withdraw, plan) without the `X-Pistachio-CSRF` header.
`fetchApi` reads the token from `GET /admin/api/csrf` and sends it on every
admin write; a raw `fetch` to such a door uses `csrfHeaders` from
`src/api/client/csrf.ts`. The token changes each time the server starts, so it
is read again before each write and never stored. The dev server's origin,
`http://localhost:3031`, is one the server accepts.

## Tech Stack

- React 19
- TypeScript
- Vite
- TailwindCSS
- Zustand (state)
