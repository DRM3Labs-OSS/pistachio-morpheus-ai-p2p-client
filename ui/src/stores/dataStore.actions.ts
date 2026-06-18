/**
 * DataStore secondary actions - bootstrap init, targeted refreshes, expired
 * session loading, and the authoritative post-mutation apply. Extracted from
 * dataStore.ts so the store file stays focused on wiring. Behavior unchanged.
 */

import { walletApi, pricingApi, sessionsApi } from "../api/client";
import type { WalletInfo } from "../types";
import {
  deriveLanes,
  type ExpiredSessionEntry,
  type BootstrapResponse,
} from "./dataStore.helpers";
import type { DataState } from "./dataStore.types";

type Set = (
  partial: Partial<DataState> | ((state: DataState) => Partial<DataState>),
) => void;
type Get = () => DataState;

// Initialize from a single bootstrap response (replaces 6+ parallel fetches).
// When the /mor/v1/bootstrap endpoint is available, the onboarding flow calls
// this instead of initialize(). Falls through to initialize() if bootstrap data
// is incomplete.
export function initializeFromBootstrap(
  set: Set,
  get: Get,
  bootstrap: BootstrapResponse,
): void {
  const models = bootstrap.models || [];
  const sessions = bootstrap.sessions || [];
  const pricing = bootstrap.pricing || [];
  const wallet = bootstrap.wallet || null;
  const sdkStatus = bootstrap.sdkStatus || null;
  const health = (bootstrap.health || null) as DataState["health"];

  // Derive staked counts + lanes from sessions
  const { totalLanes, modelsWithLanes } = deriveLanes(models, sessions);

  // Extract cache status
  const cache = (health as any)?.extended || (health as any)?.cache;
  const chainUrl = cache?.url || cache?.cacheUrl || "";
  const chainLatencyMs = cache?.lastFetchMs || 0;
  const cacheConnected = cache?.cacheConnected ?? cache?.connected ?? true;
  const chainHealth: DataState["chainHealth"] = !cacheConnected
    ? "down"
    : "healthy";

  // Determine default view
  const isGateway = sdkStatus?.isGateway;
  const defaultView: "admin" | "inference" = isGateway ? "inference" : "admin";

  set({
    models,
    sessions,
    pricing,
    wallet,
    health,
    sdkStatus,
    modelsWithLanes,
    totalLanes,
    stakedModelCount: modelsWithLanes.length,
    chainHealth,
    chainUrl,
    chainLatencyMs,
    viewMode: defaultView,
    initialized: true,
    loading: false,
    error: null,
    lastRefresh: Date.now(),
    lastPricingRefresh: Date.now(),
    sessionsHydrated: true,
    // Bootstrap payload doesn't include the expired list; the background
    // loader still fires on app start. Marking hydrated here would leave
    // Dashboard/Wallet's Claimable tile stuck at zero with no skeleton
    // while the actual expired fetch is still pending. Leave it false —
    // loadExpiredSessions() flips it true on first resolve.
  });
  get().loadExpiredSessions();
}

// Refresh just wallet balance (including stakes on hold)
export async function refreshWallet(set: Set): Promise<void> {
  try {
    const [walletResult, stakesResult] = await Promise.all([
      walletApi.getInfo(),
      walletApi
        .getStakesOnHold()
        .catch(() => ({ ok: false as const, error: "Stakes failed" })),
    ]);
    if (walletResult.ok && walletResult.data) {
      let walletData = walletResult.data;
      if (stakesResult.ok && stakesResult.data) {
        walletData = {
          ...walletData,
          stakesAvailable: stakesResult.data.available,
          stakesOnHold: stakesResult.data.onHold,
        };
      }
      const acct = walletResult.data.accounting ?? null;
      set((state) => ({
        wallet: walletData,
        chainAccounting: acct ?? state.chainAccounting,
      }));
    }
  } catch {
    console.error("[DataStore] Wallet refresh failed");
  }
}

// Refresh pricing data
export async function refreshPricing(set: Set, get: Get): Promise<void> {
  const state = get();
  // Don't refresh too frequently (every 60 seconds max)
  if (Date.now() - state.lastPricingRefresh < 60000) return;

  try {
    const pricingResult = await pricingApi.getAll();
    if (pricingResult.ok && pricingResult.data) {
      set({
        pricing: pricingResult.data.models,
        lastPricingRefresh: Date.now(),
      });
    }
  } catch {
    // Silently fail pricing refresh
  }
}

export async function loadExpiredSessions(set: Set, get: Get): Promise<void> {
  try {
    const result = await sessionsApi.getExpired();
    if (result.ok && result.data) {
      const accounting = get().chainAccounting;
      const canonicalComplete = !!accounting && accounting.partial === false;
      const rawExpired = result.data.expired as ExpiredSessionEntry[];
      set({
        expiredSessions: rawExpired,
        expiredReclaimableMor: canonicalComplete
          ? accounting!.reclaimable_mor
          : result.data.totalReclaimableMor,
        expiredHydrated: true,
      });
    } else {
      // The endpoint responded but not ok. Mark hydrated so the UI
      // surfaces the last-known value honestly rather than skeletoning
      // forever on a failing backend.
      set({ expiredHydrated: true });
    }
  } catch {
    // Non-fatal; leave last known values, but acknowledge that we
    // tried — the skeleton shouldn't keep pulsing if the network is
    // simply down.
    set({ expiredHydrated: true });
  }
}

type AuthoritativeSnap = Parameters<DataState["applyAuthoritativeState"]>[0];

export function applyAuthoritativeState(
  set: Set,
  get: Get,
  snap: AuthoritativeSnap,
): void {
  set((state) => {
    const next: Partial<DataState> = {};
    if (snap.wallet) {
      next.wallet = state.wallet
        ? { ...state.wallet, ...snap.wallet }
        : (snap.wallet as WalletInfo);
    }
    if (snap.expired) {
      next.expiredSessions = snap.expired.list;
      next.expiredReclaimableMor =
        snap.expired.totalExpiredMor || snap.expired.totalReclaimableMor;
      next.expiredHydrated = true;
    }
    if (snap.sessions) {
      next.sessions = snap.sessions;
      next.totalLanes = snap.sessions.reduce((sum, s) => sum + s.lanes, 0);
      next.stakedModelCount = snap.sessions.length;
      next.sessionsHydrated = true;
    }
    return next;
  });
  get().refreshWallet();
}
