# Morpheus SDK Web UI

React frontend for the Rust SDK. Connects to the SDK HTTP API on port 3030.

## Quick Start

```bash
# Install dependencies
npm install

# Start dev server (SDK must be running on port 3030)
npm run dev

# Build for production
npm run build
```

## Requirements

The SDK server must be running:

```bash
# In the repo root
./target/release/pistachio serve
# Now the API is available on http://localhost:3030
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

The UI proxies API calls through Vite to the SDK on port 3030. See `vite.config.ts`.

## Tech Stack

- React 18
- TypeScript
- Vite
- TailwindCSS
- Zustand (state)
