# TypeScript Server Example

Express server using Rusty MOR SDK native bindings. OpenAI-compatible API.

**Self-contained.** No external proxy, no inference-bus, no Go code.

## Prerequisites

1. Build the Node.js bindings first:
   ```bash
   cd ../../bindings/nodejs
   npm install
   npm run build
   ```

2. Set environment variables:
   ```bash
   export MORPHEUS_PRIVATE_KEY="0x..."
   export MORPHEUS_RPC_URL="https://arbitrum-sepolia.infura.io/v3/..."
   export MORPHEUS_DIAMOND_ADDRESS="0x..."
   ```

## Setup

```bash
npm install
```

## Run

```bash
# Development (with tsx)
npm run dev

# Production
npm run build
npm start
```

## Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/models` | List available models |
| POST | `/v1/chat/completions` | OpenAI-compatible chat |
| GET | `/sessions` | List active sessions (stakes) |
| GET | `/lanes` | Lane statistics |
| GET | `/wallet` | Wallet balance |
| GET | `/health` | Health check |

## Example Usage

```bash
# List models
curl http://localhost:3000/models

# Chat completion
curl -X POST http://localhost:3000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "llama-3.3-70b",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'

# Check lanes
curl http://localhost:3000/lanes
```

## Architecture

```
TypeScript/Express Server
         |
         v
    @rusty-mor/sdk (native module)
         |
         v (FFI)
    rusty_mor_sdk (Rust)
         |
         v (TCP)
    Morpheus Providers
```

No proxy. No Go code. Direct native bindings.
