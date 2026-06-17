# MOR Staking Options — Where Should You Stake?

Morpheus has three ways to use MOR for AI inference. Each has different trade-offs.

## The Three Planes

### 1. Pistachio (Diamond Contract — Direct P2P)

Lock MOR in the SessionRouter contract, get a direct connection to an AI provider. No middleman, no gateway, no one reading your prompts. Your binary talks directly to the provider over the MOR RPC protocol.

**Contract:** `0x6aBE1d282f72B474E54527D93b979A4f64d3030a` (Base)

**How it works:**
- Lock MOR → session opens → inference for the duration
- `stipend = (stake × computeBalance) / (totalMORSupply × 100)`
- 10 MOR ≈ 23 min session at current network state
- Full stake returns on normal close; provider payment is handled by protocol funding, not deducted from the user's stake

**Best for:** Developers, builders, privacy-conscious users, anyone running agents or automation.

### 2. Builder Subnet Staking (BuilderSubnets Contract)

Stake MOR into builder "subnets" (projects/agents) to direct 24% of daily MOR emissions toward those builders. You earn MOR yield proportional to your stake. Linked wallets also get inference credits on the gateway.

**Contract:** `0x42BB446eAE6dca7723a9eBdb81EA88aFe77eF4B9` (Base)

**How it works:**
- Stake MOR into a subnet → earn share of ~3,456 MOR/day builder emissions
- `reward = (your_stake / total_staked) × daily_builder_emissions`
- 1% fee on withdraw, 2% fee on claim, plus per-subnet builder fee
- 7+ day lock period per subnet

**Current pool state (2026-03-31):** 8.4M MOR staked across all subnets. At ~3,456 MOR/day emissions, that's ~15% APR. Per 1 MOR staked: ~0.00041 MOR/day. A 180 MOR stake earns ~$0.10/day at current prices.

**Best for:** MOR holders who want passive yield while supporting specific projects.

### 3. Gateway Credits (app.mor.org)

Link your wallet at `app.mor.org`. Your MOR balance determines daily inference credits. OpenAI-compatible API — change your base URL and go.

**How it works:**
- Connect wallet → MOR balance → daily credit allocation
- `UserMax = (DailyBudget / MOR_Supply) × User_MOR_Balance`
- Also accepts credit card (Stripe) and crypto (Coinbase Commerce)
- OAuth2 authentication (email + wallet link)

**Best for:** Users who want a familiar API experience without managing sessions or providers.

## Side-by-Side Comparison

| | Pistachio (Diamond) | Builder Staking | Gateway (app.mor.org) |
|---|---|---|---|
| **Access** | Wallet only, permissionless | Wallet + dashboard | Email/OAuth + wallet link |
| **What you get** | Direct P2P inference sessions | MOR yield + inference credits | Centralized gateway API |
| **Lock period** | Session duration (minutes-hours) | 7+ days per subnet | None (balance-based) |
| **Privacy** | P2P — no middleman sees your prompts | N/A (staking only) | Gateway sees all prompts |
| **Gas costs** | Per-session restaking ($0.01/cycle) | Stake/unstake only | None |
| **Returns** | Inference access (pay only for compute used) | MOR emissions (24% daily pool) | Inference credits |
| **Architecture** | Client → Provider (direct) | Stake → Earn | Client → Gateway → Provider |
| **Rate limits** | Network-level only | N/A | Gateway-imposed |
| **Session mgmt** | Auto-stake, auto-restake, auto-reclaim | Manual stake/unstake | None needed |
| **Models** | Choose any provider, any model | N/A | Gateway-selected |
| **KYC** | None | None | Email required |

## When to Use What

**Use Pistachio if you:**
- Run agents, bots, or automation that need always-on inference
- Care about privacy (no middleman reading prompts)
- Want to choose your provider and model
- Are a developer building on Morpheus

**Use Builder Staking if you:**
- Want passive MOR yield while holding
- Want to support specific builder projects
- Don't need direct inference access (or use gateway credits as a bonus)

**Use the Gateway if you:**
- Want the simplest possible setup (change base URL, done)
- Are evaluating Morpheus casually
- Don't mind a centralized gateway seeing your traffic
- Want credit card payment option

## Stake More, Pay Less Gas

The more MOR you lock into a single session, the longer that session lasts, and
the less often you have to pay ETH gas to restake. Your full MOR stake returns
on close (minus a small protocol fee), so larger stakes are not "spent" — they
just buy longer sessions and fewer open/close cycles.

| MOR staked | Session duration | Restakes/year (5 models) |
|------------|------------------|--------------------------|
| 20 MOR | ~23 min | very high (gas-heavy) |
| 220 MOR | ~4.2 hours | moderate |
| 1,020 MOR | ~19 hours | low |
| 5,020 MOR | ~3.3 days | very low |
| 20,020 MOR | ~13 days | minimal |

Longer sessions = fewer restakes = less ETH gas. Builder staking and a hosted
gateway have no equivalent gas optimization — they don't use per-session staking.

## The Real Math (2026-03-31)

**Builder staking at 180.5 MOR:**
- Pool: 8,403,283 MOR total staked
- Your share: 0.0021%
- Daily yield: ~0.074 MOR (~$0.10/day)
- Annual yield: ~27 MOR (~$35/year)
- APR: ~15%

**Pistachio Compute at 180.5 MOR:**
- ~6.9 hours of direct P2P inference per session
- Choose any model, any provider, private
- Auto-restake keeps sessions alive
- Staking more MOR per session cuts the restake count and the annual gas bill

Builder staking is passive income. Pistachio is active utility. At current pool sizes, the builder yield is modest — Pistachio delivers dramatically more value per MOR for anyone who actually uses inference.

## Contract Addresses

| Contract | Address | Chain |
|----------|---------|-------|
| LumerinDiamond (SessionRouter) | `0x6aBE1d282f72B474E54527D93b979A4f64d3030a` | Base |
| MOR Token | `0x7431aDa8a591C955a994a21710752EF9b882b8e3` | Base |
| BuilderSubnets | `0x42BB446eAE6dca7723a9eBdb81EA88aFe77eF4B9` | Base |

## Cross-Protocol: MOR vs DIEM (Venice) Staking Economics

Tokenized inference access is emerging as an asset class. Two protocols offer perpetual daily compute for a one-time token purchase:

| | MOR (Morpheus) | DIEM (Venice) |
|---|---|---|
| **1 unit = $1/day compute** | ~$650 in MOR staked | ~$849 per DIEM token |
| **Direct node (Pistachio)** | ~$320:$1/day | N/A |
| **Gateway API stake** | ~$650:$1/day | $849:$1/day |
| **Market cap** | ~$9M (MOR at $1.30) | ~$300M+ (VVV at $7) |
| **Gateway cut** | ~30% markup over direct | N/A (DIEM is the only path) |

**Key insight:** Using Pistachio (consumer node, direct P2P) gets you $1/day of inference for ~$320 in MOR. The Morpheus gateway API charges ~$650 for the same $1/day - a ~30% markup for the convenience of a centralized endpoint.

Pistachio eliminates that markup. Direct-to-provider, no middleman, no 30% cut.

**Alpha signal:** MOR is 24-62% cheaper than DIEM for equivalent daily compute access. At a $9M market cap vs $300M+, the market hasn't priced in this equivalence. If tokenized inference access becomes a recognized asset class, MOR reprices toward parity with DIEM on a per-dollar-of-daily-compute basis.

## Open Questions

- The Pistachio direct stake ratio should be periodically recalculated from current `computeBalance` and `totalMORSupply`.
- The direct-vs-gateway price comparison should be treated as directional until current gateway rates are rechecked.
- MOR:DIEM parity tracking belongs in product analytics, not in the as-built Pistachio docs.

---

*Data current as of April 2026. Staking factors and session durations change with network state.*
