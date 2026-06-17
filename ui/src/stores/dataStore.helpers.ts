/**
 * DataStore helpers - shared types and pure data-shaping functions.
 *
 * Extracted from dataStore.ts to keep the store file focused on the zustand
 * wiring. Behavior is unchanged; these are the merge/derive routines that the
 * initialize / refresh / forceRefresh / bootstrap paths all share.
 */

import type { ModelPricing, AuthInfo, SdkStatus } from "../api/client";
import type { ModelSpec, SessionInfo, WalletInfo } from "../types";

/** One entry in the Expired Sessions list, as returned by /api/sessions/expired. */
export interface ExpiredSessionEntry {
  sessionId: string;
  modelId: string;
  modelName: string;
  stakeMor: string;
  expiredHoursAgo: number;
  source?: "receipt" | "chain" | "chain_only";
}

// Cache status from SDK health endpoint
export interface CacheStatus {
  // Old field names (cache.*)
  url?: string;
  connected?: boolean;
  ageSeconds?: number;
  lastFetchMs?: number;
  error?: string | null;
  // New field names (extended.*)
  cacheUrl?: string;
  cacheConnected?: boolean;
  cacheAgeSeconds?: number;
  // Shared
  providers: number;
  bids: number;
  totalSessions?: number;
  activeLanes?: number;
  blocksBehind?: number;
}

export interface HealthState {
  status: string;
  version: string;
  cache?: CacheStatus;
  extended?: CacheStatus;
}

/** Shape of the /mor/v1/bootstrap response from chain (via SDK proxy).
 *  When the bootstrap endpoint is available, the entire store initializes
 *  from this single response instead of 6+ parallel API calls.
 */
export interface BootstrapResponse {
  pass?: { tier: string | null; capacityMor: number; hasNft: boolean };
  marketplace?: {
    providers: unknown[];
    providerCount: number;
    totalBids: number;
  };
  sessions?: SessionInfo[];
  models?: ModelSpec[];
  wallet?: WalletInfo;
  health?: {
    status: string;
    version: string;
    cache?: CacheStatus;
    extended?: CacheStatus;
  };
  sdkStatus?: SdkStatus;
  pricing?: ModelPricing[];
}

// chain health status
export type chainHealth = "healthy" | "degraded" | "down";

// Degraded threshold: >1s response time
export const DEGRADED_LATENCY_MS = 1000;
// Number of slow responses before marking degraded
export const DEGRADED_THRESHOLD = 3;

// Context probe result (persists across navigation)
export interface ContextProbeResult {
  size: number;
  passed: boolean;
  latencyMs?: number;
  error?: string;
}

export interface ContextProbeState {
  running: boolean;
  modelId: string | null;
  currentSize: number;
  results: ContextProbeResult[];
  maxVerified: number;
}

/**
 * Ensure every staked session has a corresponding model entry. Mutates and
 * returns the passed-in `models` array. Fixes the case where a model is staked
 * but missing from the catalog/SDK model list (so it still shows in selectors).
 *
 * `useDisplayNameFallback` mirrors the slightly richer display-name resolution
 * the initialize() path used (hex truncation, modelId lookup); the refresh
 * paths used the plainer `session.model` fallback.
 */
export function ensureSessionModels(
  models: ModelSpec[],
  sessions: SessionInfo[],
  useDisplayNameFallback: boolean,
): ModelSpec[] {
  const modelIds = new Set(models.map((m) => m.id));
  const modelDisplayNames = new Set(
    models.map((m) => (m.displayName || "").toLowerCase()),
  );
  for (const session of sessions) {
    const hasById =
      modelIds.has(session.model) || modelIds.has(session.modelId);
    const hasByName = modelDisplayNames.has(
      (session.model || "").toLowerCase(),
    );
    if (!hasById && !hasByName) {
      let displayName = session.model;
      if (useDisplayNameFallback) {
        const modelKey = session.modelId || session.model || "";
        const isHex = modelKey.startsWith("0x") && modelKey.length > 20;
        const matchByModelId = models.find((m) => m.id === session.modelId);
        displayName =
          matchByModelId?.displayName ||
          (isHex ? modelKey.slice(0, 10) + "..." : modelKey);
      }
      models.push({
        id: session.model,
        displayName,
        family: "unknown",
        status: "unknown" as const,
        lanes: session.lanes,
        contextWindow: 0,
        capabilities: [],
        modes: [],
        speedTier: "balanced" as const,
        costTier: "allotment" as const,
      } as ModelSpec);
      modelIds.add(session.model);
    }
  }
  return models;
}

/**
 * Derive lane totals from sessions (blockchain source of truth) and override
 * model.lanes so dashboard / models / chat all agree. Mutates `models`.
 * Returns the total lane count and the filtered models-with-lanes list.
 */
export function deriveLanes(models: ModelSpec[], sessions: SessionInfo[]): {
  totalLanes: number;
  modelsWithLanes: ModelSpec[];
} {
  const totalLanes = sessions.reduce((sum, s) => sum + s.lanes, 0);
  const sessionLanesByModel: Record<string, number> = {};
  for (const s of sessions) {
    sessionLanesByModel[s.model] =
      (sessionLanesByModel[s.model] || 0) + s.lanes;
  }
  for (const m of models) {
    const sessionLanes =
      sessionLanesByModel[m.id] || sessionLanesByModel[m.displayName] || 0;
    if (sessionLanes > 0) m.lanes = sessionLanes;
  }
  const modelsWithLanes = models.filter((m) => (m.lanes ?? 0) > 0);
  return { totalLanes, modelsWithLanes };
}

/**
 * Merge fresh stakes-on-hold data into wallet info, preserving previous
 * stake values when the fresh read failed. `prevWallet` is the previous store
 * wallet used as a last-resort source for stake fields.
 */
export function mergeStakesOnHold(
  walletData: WalletInfo | null,
  stakesResult:
    | { ok: true; data: { available: string; onHold: string } }
    | { ok: false; error: string }
    | { ok: boolean; data?: { available: string; onHold: string } },
  prevWallet: WalletInfo | null,
): WalletInfo | null {
  if (walletData && stakesResult.ok && stakesResult.data) {
    return {
      ...walletData,
      stakesAvailable: stakesResult.data.available,
      stakesOnHold: stakesResult.data.onHold,
    };
  }
  if (walletData && prevWallet) {
    return {
      ...walletData,
      stakesAvailable: prevWallet.stakesAvailable,
      stakesOnHold: prevWallet.stakesOnHold,
    };
  }
  return walletData;
}

export { type ModelPricing, type AuthInfo, type SdkStatus };
