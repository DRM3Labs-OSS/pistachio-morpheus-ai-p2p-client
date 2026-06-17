# Pistachio E2E Test

Run this before a release. No mocks.

## Prerequisites

- Fresh machine or clean `~/.pistachio`.
- Wallet has ETH and MOR on Base.
- Current release candidate built.

## Steps

1. Install or run the release candidate.

```bash
pistachio --version
pistachio config set private-key
pistachio serve
```

2. Open the dashboard.

```text
http://localhost:19377
```

3. Check status and wallet.

```bash
curl http://localhost:19377/inference/api/sdk/status
curl http://localhost:19377/admin/api/wallet
```

4. Open a session.

```bash
curl -X POST http://localhost:19377/admin/api/sessions \
  -H 'content-type: application/json' \
  -d '{"model":"llama-3.3-70b","stake":10}'
```

5. Confirm sessions.

```bash
curl http://localhost:19377/admin/api/sessions
curl http://localhost:19377/admin/api/sessions/expired
```

6. Send inference.

```bash
curl -X POST http://localhost:19377/inference/v1/chat/completions \
  -H 'content-type: application/json' \
  -d '{"model":"llama-3.3-70b","messages":[{"role":"user","content":"Reply with ok."}]}'
```

7. Check logs and diagnostics.

```bash
curl http://localhost:19377/admin/api/logs
curl http://localhost:19377/admin/api/diagnostic-report
```

## Pass Criteria

- UI reaches dashboard without JSON parse errors.
- Wallet shows free MOR/ETH.
- Sessions page shows active staked session after chain/provider indexing.
- Chat returns a valid model response.
- No stale route usage such as `/wallet` or `/sessions` without `/admin/api`.
