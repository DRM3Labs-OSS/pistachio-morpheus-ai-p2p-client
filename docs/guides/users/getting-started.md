# Getting Started

This guide gets a fresh Pistachio install to the first inference request.

## Prerequisites

You need:

1. A wallet private key for a Base-compatible Ethereum wallet.
2. ETH on Base for gas (~$5 is plenty).
3. MOR on Base for staking (10-20 MOR to start).

There is no account, pass, or signup. Your wallet is your identity, and your
staking capacity is simply the MOR your wallet holds.

**MOR is collateral, not payment.** Your full MOR stake returns when sessions close. Providers are paid by Morpheus protocol emissions. Your only real cost is ETH gas (~$0.01 per open/close cycle).

## 0. Readiness Check

```bash
pistachio doctor
```

This verifies all prerequisites in one command. Fix any issues it reports before proceeding.

## 1. Configure Wallet

```bash
pistachio config set private-key
```

The key stays local in `~/.pistachio/config.toml`.

## 2. Start Pistachio

```bash
pistachio serve
```

Open:

```text
http://localhost:19377
```

The UI checks `/inference/api/sdk/status` and then guides you through wallet setup.

## 3. Check Wallet

```bash
curl http://localhost:19377/admin/api/wallet
```

`/admin/api/wallet` returns balances only. Active staked sessions and claimable sessions live under `/admin/api/sessions`.

## 4. Stake a Session

Use the dashboard Sessions page, or call:

```bash
curl -X POST http://localhost:19377/admin/api/sessions \
  -H 'content-type: application/json' \
  -d '{"model":"llama-3.3-70b","stake":10}'
```

## 5. Chat

```bash
curl -X POST http://localhost:19377/inference/v1/chat/completions \
  -H 'content-type: application/json' \
  -d '{
    "model": "llama-3.3-70b",
    "messages": [{"role": "user", "content": "Say hello in one sentence."}]
  }'
```

Local mode does not require a bearer token. Gateway mode does.

## Troubleshooting

| Symptom | Check |
|---|---|
| No wallet configured | Run `pistachio config set private-key`, then restart. |
| No MOR | Bridge/swap MOR to Base. |
| No ETH | Bridge ETH to Base for gas. |
| No usable session | Open a session and wait for provider/chain indexing. |
| Session totals look stale | Check [../../architecture/pistachio/wallet-accounting.md](../../architecture/pistachio/wallet-accounting.md). |
