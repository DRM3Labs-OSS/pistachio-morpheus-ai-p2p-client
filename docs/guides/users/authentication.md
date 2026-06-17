# Authentication — What Users Need to Know

> User-facing explanation of how Pistachio authentication works.

## Local Mode (`pistachio serve`)

**No API keys. No bearer tokens. No accounts.**

Your staking wallet is your identity. Set it once:

```bash
pistachio config set private-key
```

Then use the API with zero auth headers:

```bash
curl http://localhost:19377/inference/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model": "llama-3.3-70b", "messages": [{"role": "user", "content": "Hello"}]}'
```

### What You Need

1. **A staking wallet** — secp256k1 private key (0x-prefixed hex)
2. **MOR tokens** — for staking (see [getting started](getting-started.md))
3. **ETH on Base** — for gas fees

There is no account, pass, or signup. Your staking capacity is simply the MOR
your wallet holds: stake more to open longer sessions and restake less often.

### Claude Code Integration

```bash
export ANTHROPIC_BASE_URL=http://localhost:19377/inference
claude
```

No `ANTHROPIC_API_KEY` needed in local mode.

## Gateway Mode (`pistachio gateway`)

A hosted gateway (any instance you deploy) requires a bearer token:

```bash
curl https://your-gateway.example.com/inference/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer pst_your_key_here" \
  -d '{"model": "llama-3.3-70b", "messages": [{"role": "user", "content": "Hello"}]}'
```

Gateway API keys are managed in the dashboard under API Keys.

## How It Works (Technical)

Your wallet private key never leaves your machine. Here's what happens under the hood:

1. **Direct chain reads:** Pistachio reads all session, marketplace, and balance data directly from Base-chain smart contracts via RPC. No intermediate API, no cache layer.

2. **On-chain staking:** Your wallet signs staking transactions (`openSession`, `closeSession`) directly against the Morpheus Diamond contract. MOR is locked as collateral and returned on close.

3. **Capacity is your MOR balance:** there is no off-chain gate. How much you can stake is simply how much MOR your wallet holds.

4. **Provider communication:** Inference requests go directly to providers via the MOR RPC protocol (TCP). Each request is signed with a session-specific key that proves you hold an active staked session.

5. **No shared secrets:** There is no API key embedded in the binary. Your wallet is your identity.

## Key Security

**Your private key is your staking key and your identity credential.**

| If compromised... | What the attacker gets |
|---|---|
| Staking wallet key | Full wallet control — MOR staking and inference access. **Catastrophic.** |

Protect your staking wallet private key as you would any cryptocurrency wallet key. Never share it, never commit it to git, never put it in a public location.

**Recommended for server deployments:** Use a dedicated low-balance hot wallet with only the MOR needed for staking and ETH for gas. Keep high-value holdings in a separate cold wallet.
