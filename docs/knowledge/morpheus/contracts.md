# Morpheus Contracts Used by Pistachio

Status: current reference for Pistachio's Morpheus-side contract dependencies.

All addresses are on Base mainnet.

| Contract | Address | Purpose |
|---|---|---|
| Morpheus Diamond / SessionRouter | `0x6aBE1d282f72B474E54527D93b979A4f64d3030a` | Open sessions, close sessions, enumerate user sessions, read session state, withdraw user stakes. |
| MOR token | `0x7431aDa8a591C955a994a21710752EF9b882b8e3` | ERC-20 token staked into sessions. |

## Functions Pistachio Uses

| Function | Used for |
|---|---|
| `balanceOf(wallet)` on MOR token | Free MOR balance. |
| `allowance(wallet, diamond)` | Approval checks before staking. |
| `approve(diamond, amount)` | MOR approval before `openSession`. |
| `openSession(...)` | Open a staked inference session. |
| `closeSession(receipt, signature)` | Close expired sessions and return MOR. |
| `getUserSessions(wallet, offset, limit)` | Enumerate historical session IDs for a wallet. |
| `getSession(sessionId)` / raw session read | Bucket sessions as active, claimable, or closed. |
| `getUserStakesOnHold(wallet)` | Read post-close hold buckets. |
| `withdrawUserStakes(wallet, iterations)` | Withdraw hold-bucket MOR after timelock. |

## RPC Configuration

These reads and writes use generic Base JSON-RPC providers, not a Morpheus-specific RPC. See [../../guides/developers/rpc-configuration.md](../../guides/developers/rpc-configuration.md).
