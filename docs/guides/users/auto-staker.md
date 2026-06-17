# Auto-Staker (Plan Manager)

The auto-staker manages session staking automatically. Pick a template, start it, and Pistachio keeps sessions open across your selected models.

## How It Works

1. Choose a staking template (stock or custom)
2. Start the plan manager
3. The plan ticks every ~30 seconds:
   - Counts active sessions per model vs template targets
   - Reclaims expired sessions (closes on-chain, recovers MOR)
   - Opens new sessions where the count is under target
   - Renews sessions approaching expiry (preventive restake)

## Stock Templates

Pistachio ships a large set of stock templates (all-in single-model, model-family,
strategy, capability, and use-case presets). A few examples:

| Template | Models | MOR/session | Strategy |
|---|---|---|---|
| **Core Models** | 6 throughput-tested models (balanced fill) | 20 | Percentage |
| **Top Models** | Kimi K2.5, GLM-5, GLM 5.1, Kimi K2.6 (10 each, 40 lanes) | 10 | Fixed |
| **Rob's Mixed Tape** | MiniMax-M2.5, Kimi K2.5, Qwen3 Next 80B (2 each, 6 lanes) | 20 | Fixed |
| **Fast Models** | Fastest low-latency models (3 each) | 20 | Fixed |

The stock list changes as the marketplace changes. The Auto-Staker page in the
dashboard always shows the current full list with exact targets — treat it as the
source of truth (`src/plan/templates.rs`).

## Modes

- **Fixed**: each model gets a specific number of sessions
- **Percentage**: MOR is distributed by percentage, always filling the model with the fewest active sessions first (balanced fill)

## Start/Stop

Dashboard: Auto-Staker page, click Start/Stop.

API:
```
POST /admin/api/plan/start
POST /admin/api/plan/stop
```

Set template:
```
PUT /admin/api/preferences { "active_template": "core-models" }
```

## Auto-Reclaim

When auto-reclaim is ON (default) and the plan is NOT running, expired sessions are automatically closed on each background refresh cycle (~5 minutes). When the plan IS running, the plan tick handles reclaim.

Toggle via Sessions page or:
```
PUT /admin/api/preferences { "auto_reclaim": "true" }
```

## Session Lifecycle

- Sessions last based on MOR staked (7 MOR ~ 10 min, 20 MOR ~ 23 min, 50 MOR ~ 2 hrs)
- The plan auto-renews expiring sessions before they die
- If a session expires, the plan reclaims MOR and restakes
- MOR always returns in full on close (staking, not spending)

## Custom Templates

Create via the dashboard Auto-Staker page. Pick models, set target sessions per model, set MOR per session. Saved to SQLite, persists across restarts.
