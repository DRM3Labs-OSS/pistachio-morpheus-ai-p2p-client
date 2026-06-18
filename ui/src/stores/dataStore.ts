/**
 * DataStore - Global cached data for models, sessions, wallet
 *
 * Loaded once during splash screen, then background refreshed.
 * All pages read from this store instead of fetching directly.
 *
 * This solves:
 * - Slow page loads (no re-fetching on every navigation)
 * - Data consistency (Dashboard and Sessions see same data)
 * - Better offline/SDK-down handling (cached data still works)
 *
 * Shared types and pure data-shaping helpers live in ./dataStore.helpers.
 */

import { create } from "zustand";
import type {
  ExpiredSessionEntry,
  BootstrapResponse,
  CacheStatus,
  ContextProbeResult,
  ContextProbeState,
  chainHealth,
} from "./dataStore.helpers";
import type { DataState } from "./dataStore.types";
import { fetchCoreData } from "./dataStore.fetch";
import { runInitialize } from "./dataStore.init";
import {
  initializeFromBootstrap,
  refreshWallet,
  refreshPricing,
  loadExpiredSessions,
  applyAuthoritativeState,
} from "./dataStore.actions";

// Re-export shared types so existing `from "../stores/dataStore"` imports keep
// resolving (ContextProbeResult is consumed across pages, the rest are public).
export type {
  ExpiredSessionEntry,
  BootstrapResponse,
  CacheStatus,
  ContextProbeResult,
  ContextProbeState,
  chainHealth,
};
export type { DataState } from "./dataStore.types";

export const useDataStore = create<DataState>((set, get) => ({
  // Initial state
  models: [],
  sessions: [],
  wallet: null,
  chainAccounting: null,
  health: null,
  pricing: [],
  auth: null,
  viewMode: "admin",
  sdkStatus: null,
  initialized: false,
  loading: false,
  lastRefresh: 0,
  lastPricingRefresh: 0,
  error: null,
  modelsWithLanes: [],
  totalLanes: 0,
  autoReclaimEnabled: true,
  stakedModelCount: 0,
  expiredSessions: [],
  expiredReclaimableMor: "0",
  sessionsHydrated: false,
  expiredHydrated: false,

  // Context probe (persists across navigation)
  contextProbe: {
    running: false,
    modelId: null,
    currentSize: 0,
    results: [],
    maxVerified: 0,
  },
  setContextProbe: (updater) =>
    set((state) => ({
      contextProbe:
        typeof updater === "function" ? updater(state.contextProbe) : updater,
    })),

  // chain status
  chainHealth: "healthy",
  chainUrl: "",
  chainLatencyMs: 0,
  chainSlowCount: 0,

  // Initialize - called once during splash. Body lives in dataStore.init.
  initialize: () => runInitialize(set, get),

  // Background refresh - updates data without blocking UI
  refresh: async () => {
    const state = get();
    if (state.loading) return;

    // Don't refresh too frequently
    if (Date.now() - state.lastRefresh < 5000) return;

    try {
      const r = await fetchCoreData(state, { withAccounting: true });
      set({
        health: (r.health ?? state.health) as DataState["health"],
        models: r.models,
        sessions: r.sessions,
        wallet: r.wallet,
        chainAccounting:
          (r.chainAccounting as DataState["chainAccounting"]) ??
          state.chainAccounting,
        modelsWithLanes: r.modelsWithLanes,
        totalLanes: r.totalLanes,
        stakedModelCount: r.stakedModelCount,
        lastRefresh: Date.now(),
        sessionsHydrated: true,
      });
    } catch {
      // Silently fail background refresh; still mark hydrated so the UI can
      // render an honest 0 (nothing loaded, not "maybe loading").
      set({ sessionsHydrated: true });
    }
  },

  // Force refresh - bypasses throttle, use after mutations (stake, reclaim, etc.)
  forceRefresh: async () => {
    set({ lastRefresh: 0 }); // Reset throttle
    try {
      const state = get();
      const r = await fetchCoreData(state, { withPrefs: true });
      const patch: Partial<DataState> = {
        health: (r.health ?? state.health) as DataState["health"],
        models: r.models,
        sessions: r.sessions,
        wallet: r.wallet,
        modelsWithLanes: r.modelsWithLanes,
        totalLanes: r.totalLanes,
        stakedModelCount: r.stakedModelCount, // Unique models with active sessions (blockchain truth)
        lastRefresh: Date.now(),
        sessionsHydrated: true,
      };
      if (r.autoReclaimEnabled !== undefined) {
        patch.autoReclaimEnabled = r.autoReclaimEnabled;
      }
      set(patch);
    } catch {
      // Log but don't fail
      console.error("[DataStore] Force refresh failed");
      set({ sessionsHydrated: true });
    }
  },

  // Refresh just wallet balance (including stakes on hold)
  refreshWallet: () => refreshWallet(set),

  // Refresh just sessions (after staking)
  refreshSessions: async () => {
    // Full refresh to get updated sessions from blockchain
    await get().forceRefresh();
  },

  // Switch between admin and inference views
  setViewMode: (mode: "admin" | "inference") => {
    set({ viewMode: mode });
    // Sync to global for API client plane routing
    (window as any).__drm3_view_mode = mode;
  },

  // After successful staking, trigger a refresh to get exact blockchain data
  // NO optimistic updates - blockchain is source of truth
  addLaneToModel: (_modelId: string) => {
    // Just trigger a force refresh to get the actual data from blockchain
    get().forceRefresh();
  },

  // Initialize from a single bootstrap response. Body lives in dataStore.actions.
  initializeFromBootstrap: (bootstrap) =>
    initializeFromBootstrap(set, get, bootstrap),

  // Refresh pricing data
  refreshPricing: () => refreshPricing(set, get),

  loadExpiredSessions: () => loadExpiredSessions(set, get),

  applyAuthoritativeState: (snap) => applyAuthoritativeState(set, get, snap),
}));

// Start background refresh when store is used
let refreshInterval: ReturnType<typeof setInterval> | null = null;

export function startBackgroundRefresh(intervalMs = 30000) {
  if (refreshInterval) return;
  refreshInterval = setInterval(() => {
    useDataStore.getState().refresh();
  }, intervalMs);
}

export function stopBackgroundRefresh() {
  if (refreshInterval) {
    clearInterval(refreshInterval);
    refreshInterval = null;
  }
}
