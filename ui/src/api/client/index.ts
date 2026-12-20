/**
 * Pistachio - API Client
 *
 * ## Architecture
 *
 * Data sources:
 * 1. **Catalog** (morpheus-models.json) - Static model metadata, capabilities, tiers (v0.11.19: runtime fields removed)
 * 2. **SDK Server** (/api/sessions, /admin/api/models, etc) - Live blockchain data merged with static catalog
 *
 * ## Source of Truth
 *
 * **Sessions/Stakes**: The SDK's /api/sessions endpoint is the SINGLE SOURCE
 * OF TRUTH for staked sessions. This data comes directly from the blockchain
 * SessionRouter contract. NO normalization is applied - model names appear
 * exactly as they are registered on-chain.
 *
 * **Model Metadata**: The catalog provides static metadata (capabilities,
 * context windows, etc.) but lane counts come from sessions.
 *
 * ## Model Capability Suffixes
 *
 * Models use capability suffixes like `:web`, `:uncensored`, `:fast`.
 * These are REAL capabilities - `qwen3-235b:web` has web tools.
 * DO NOT normalize or merge these - they represent different models.
 *
 * ## Endpoints
 *
 * - /api/sessions - Active staking sessions (blockchain source of truth)
 * - /api/wallet - Wallet balances (ETH, MOR, staked)
 * - /api/pricing - Model pricing from bids
 * - /admin/api/models - Authoritative merged catalog + runtime overlay (v0.11.19)
 * - /inference/health - SDK health check
 * - /v1/chat/completions - OpenAI-compatible chat endpoint
 *
 * This barrel re-exports all domain modules so existing imports
 * like `from '../api/client'` continue to work unchanged.
 */

// Base utilities (re-export for advanced use cases)
export { fetchApi, setGatewayKey, getGatewayKey } from "./base";

// Domain modules — re-export all public APIs and types
// `catalogApi` removed in v0.11.19 — `/admin/api/models` is the single source.
export { modelsApi } from "./models";
export { sessionsApi, lanesApi, planApi } from "./sessions";
export { chatApi, tracesApi, circuitsApi, dispatchApi } from "./inference";
export type {
  ChatRequest,
  ChatResponse,
  Trace,
  TraceSummary,
  TracesResponse,
} from "./inference";
export { pricingApi, morPriceApi } from "./marketplace";
export type { ModelPricing, PricingResponse, MorPrice } from "./marketplace";
export { walletApi, authApi, sdkStatusApi, healthApi } from "./wallet";
export type { AuthInfo, SdkStatus } from "./wallet";
export { logsApi } from "./logs";
export type { LogLevel, LogCategory, LogEntry } from "./logs";
export { operationsApi } from "./operations";
export type {
  Operation,
  OperationKind,
  OperationStatus,
  OperationProgress,
  StartResponse,
} from "./operations";

// Dashboard API (aggregated) — depends on multiple domain modules
import { healthApi } from "./wallet";
import { sessionsApi, lanesApi } from "./sessions";
import { walletApi } from "./wallet";

export const dashboardApi = {
  getStats: async () => {
    const [health, sessions, lanes, wallet] = await Promise.all([
      healthApi.check(),
      sessionsApi.getAll(),
      lanesApi.getStatus(),
      walletApi.getInfo(),
    ]);

    return {
      health: health.data,
      sessions: sessions.data || [],
      lanes: lanes.data || [],
      wallet: wallet.data,
    };
  },
};
