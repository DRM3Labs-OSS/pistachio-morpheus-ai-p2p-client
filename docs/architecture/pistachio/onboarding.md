# Onboarding Flow (As-Built)

> How the embedded UI loads data before showing the dashboard.

## Flow

```
App.tsx mounts
  │
  ▼
Stage: 'checking'
  │  Show IntroScreen immediately
  │  Poll GET /inference/api/sdk/status up to 15s
  │  → { mode, hasWallet, walletAddress, eth, mor, isGateway }
  │
  ├─ !hasWallet ──────────────► Stage: 'wallet'
  │                              WalletSetupScreen
  │                              Block until wallet configured.
  │                              Retry: reload app
  │
  ├─ hasWallet ───────────────► Stage: 'splash'
  │                              initialize() dataStore
  │                              startBackgroundRefresh(30s)
  │                              IntroScreen holds until dataReady
  │
  └───────────────────────────► Stage: 'ready'
                                 BrowserRouter + Layout + Routes
                                 Background refresh every 30s.
```

In this build there is no account or pass gate: once a funded wallet is
configured, the UI goes straight to the splash and then the dashboard. Staking
capacity is simply the wallet's MOR balance.

## Key Files

| File | Role |
|------|------|
| `ui/src/App.tsx` | Onboarding state machine (`OnboardingStage` type) |
| `ui/src/components/IntroScreen.tsx` | Splash animation (matrix rain, glitch, reveal) |
| `ui/src/stores/dataStore.ts` | `initialize()` and background refresh |

## Stage Details

### 1. Backend and Wallet Check
- Splash renders immediately while the UI polls `/inference/api/sdk/status`.
- The UI waits up to 30 attempts at 500ms each for a definitive non-loading status.
- If no response arrives after roughly 15s, the splash remains and the UI records a backend connection error.
- `hasWallet: false` → render `WalletSetupScreen`.
- Shows both terminal and env var instructions.
- "I've set it — retry" reloads the app after wallet setup.

### 2. Splash
- `IntroScreen` component — matrix rain + MORPHEUS → PISTACHIO glitch animation.
- Splash is visible from mount through data loading.
- It has a minimum duration and holds until `dataReady`.
- In gateway mode, the app fetches `/admin/api/keys` before initialization so inference calls have a bearer token in JS memory.

### 3. Dashboard
- `BrowserRouter` mounts with all routes.
- `dataStore` is fully hydrated — zero skeleton states.
- Background refresh runs every 30 seconds.

## Bootstrap Integration

There is a dormant `initializeFromBootstrap()` path in `dataStore.ts`, but the as-built UI does not call a Pistachio `/inference/api/bootstrap` endpoint. Current startup uses `/inference/api/sdk/status` for gating and `initialize()` for the dashboard data fan-out.

## Error Handling

| Condition | Behavior |
|-----------|----------|
| `/sdk/status` unreachable for ~15s | Stay on splash and record backend connection error |
| All RPC endpoints failing during init | UI shows "Waiting for blockchain access" with a retry/countdown |

## No Browse Mode

There is no anonymous browse mode: no wallet means no access. Configure a funded
wallet to use Pistachio.
