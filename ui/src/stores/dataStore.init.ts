/**
 * DataStore initialize - the cold-boot splash path.
 *
 * Extracted from dataStore.ts so the store stays focused on wiring. Behavior is
 * unchanged: SSR hydration, parallel fast-data fetch (sessions deferred), chain
 * health derivation, then a race between session hydration and a 2s timer.
 */

import {
  modelsApi,
  walletApi,
  healthApi,
  pricingApi,
  authApi,
  sdkStatusApi,
} from "../api/client";
import type { SessionInfo } from "../types";
import {
  DEGRADED_LATENCY_MS,
  DEGRADED_THRESHOLD,
  ensureSessionModels,
  deriveLanes,
  type CacheStatus,
  type chainHealth,
} from "./dataStore.helpers";
import type { DataState } from "./dataStore.types";

type Set = (
  partial:
    | Partial<DataState>
    | ((state: DataState) => Partial<DataState>),
) => void;
type Get = () => DataState;

export async function runInitialize(set: Set, get: Get): Promise<void> {
  if (get().initialized) return;

  set({ loading: true, error: null });

  // Hydrate from SSR-injected server data if available (instant first paint)

  const serverData = (window as any).__SERVER_DATA__ as
    | {
        health?: {
          status: string;
          version: string;
          totalLanes: number;
          activeLanes: number;
          cache?: CacheStatus;
          extended?: CacheStatus;
        };
        modelCount?: number;
        modelNames?: string[];
        providerCount?: number;
        bidCount?: number;
      }
    | undefined;

  if (serverData?.health) {
    const ssrCache = serverData.health.extended || serverData.health.cache;
    // Pre-populate with server data — will be overwritten by fresh API data below
    set({
      health: serverData.health as DataState["health"],
      chainUrl: ssrCache?.url || "",
      chainLatencyMs: ssrCache?.lastFetchMs || 0,
    });
  }

  try {
    // Fetch fast data in parallel — sessions loaded in background (can take 30s+)
    const [
      healthResult,
      modelsResult,
      walletResult,
      pricingResult,
      authResult,
      sdkStatusResult,
    ] = await Promise.all([
      healthApi
        .check()
        .catch(() => ({ ok: false as const, error: "Health check failed" })),
      modelsApi
        .getAll()
        .catch(() => ({ ok: false as const, error: "Models failed" })),
      walletApi
        .getInfo()
        .catch(() => ({ ok: false as const, error: "Wallet failed" })),
      pricingApi
        .getAll()
        .catch(() => ({ ok: false as const, error: "Pricing failed" })),
      authApi.me().catch(() => ({ ok: false as const, error: "Auth failed" })),
      sdkStatusApi
        .get()
        .catch(() => ({ ok: false as const, error: "SDK status failed" })),
    ]);

    // Sessions loaded separately — don't block init
    const sessionsResult = { ok: true as const, data: [] as SessionInfo[] };

    const models =
      modelsResult.ok && modelsResult.data ? modelsResult.data : [];
    const pricing =
      pricingResult.ok && pricingResult.data ? pricingResult.data.models : [];

    // Sessions from API - exact blockchain data, no normalization
    const sessions =
      sessionsResult.ok && sessionsResult.data ? sessionsResult.data : [];

    // Ensure every staked session has a corresponding model entry.
    ensureSessionModels(models, sessions, true);

    // Derive staked counts + lanes from SESSIONS (blockchain source of truth).
    const { totalLanes, modelsWithLanes } = deriveLanes(models, sessions);

    // Extract cache status from health response (supports both old `cache` and new `extended` keys)
    const healthData =
      healthResult.ok && healthResult.data
        ? (healthResult.data as {
            cache?: CacheStatus;
            extended?: CacheStatus;
          })
        : undefined;
    const cache = healthData?.extended || healthData?.cache;
    const chainUrl = cache?.url || cache?.cacheUrl || "";
    const chainLatencyMs = cache?.lastFetchMs || 0;
    const prevSlowCount = get().chainSlowCount;

    // Track slow responses for degraded detection
    let chainSlowCount = prevSlowCount;
    if (chainLatencyMs > DEGRADED_LATENCY_MS) {
      chainSlowCount = Math.min(prevSlowCount + 1, DEGRADED_THRESHOLD);
    } else {
      chainSlowCount = Math.max(0, prevSlowCount - 1); // Recovery
    }

    // Determine chain health
    let chainHealth: chainHealth = "healthy";
    const cacheConnected = cache?.cacheConnected ?? cache?.connected ?? true;
    if (!healthResult.ok || cache?.error || !cacheConnected) {
      chainHealth = "down";
    } else if (chainSlowCount >= DEGRADED_THRESHOLD) {
      chainHealth = "degraded";
    }

    // Fetch stakes on hold (non-blocking - don't fail init if this errors)
    let walletData = walletResult.ok ? (walletResult.data ?? null) : null;
    try {
      const stakesResult = await walletApi.getStakesOnHold();
      if (stakesResult.ok && stakesResult.data && walletData) {
        walletData = {
          ...walletData,
          stakesAvailable: stakesResult.data.available,
          stakesOnHold: stakesResult.data.onHold,
        };
      }
    } catch {
      /* non-critical */
    }

    // Resolve auth and default view mode
    const authInfo = authResult.ok && authResult.data ? authResult.data : null;
    const defaultView = authInfo?.role === "inference" ? "inference" : "admin";
    // Sync to global for API client plane routing
    (window as any).__drm3_view_mode = defaultView;

    const sdkStatus =
      sdkStatusResult.ok && sdkStatusResult.data
        ? sdkStatusResult.data
        : null;

    const rawAccounting =
      walletResult.ok && walletResult.data
        ? (walletResult.data.accounting ?? null)
        : null;

    set({
      health: healthResult.ok ? (healthResult.data ?? null) : null,
      models,
      sessions,
      wallet: walletData,
      chainAccounting: rawAccounting,
      pricing,
      modelsWithLanes,
      totalLanes,
      stakedModelCount: sessions.length,
      auth: authInfo,
      viewMode: defaultView,
      sdkStatus,
      initialized: true,
      loading: false,
      lastRefresh: Date.now(),
      lastPricingRefresh: Date.now(),
      error:
        !healthResult.ok && !modelsResult.ok
          ? "SDK not responding. Network may be unavailable."
          : null,
      chainHealth,
      chainUrl,
      chainLatencyMs,
      chainSlowCount,
    });

    // Cap the splash on sessions. chain is a hard start dependency
    // (see CLAUDE.md), but a degraded chain must not pin the splash
    // indefinitely. Race refreshSessions against a 5s timer: whichever
    // resolves first unblocks the UI. Sessions keep hydrating in the
    // background; Dashboard / Wallet render skeletons on the staked
    // and claimable tiles until `sessionsHydrated` / `expiredHydrated`
    // flip true.
    //
    // `refreshSessions().catch(() => undefined)` is intentional and
    // must be INSIDE the race. Without the `.catch`, a fast chain
    // failure unwinds the promise chain through `initialize()` before
    // the 5s timer fires, and the splash reports an error state that
    // background hydration later silently contradicts.
    await Promise.race([
      get()
        .refreshSessions()
        .catch(() => undefined),
      new Promise((resolve) => setTimeout(resolve, 2000)),
    ]);

    // banner depends on the Rust-side in-memory log buffer, so it only
    // shows entries since the server last started, but that is exactly
    // the window where Pistachio's own writes could still be ghosted by
    // a stale chain.
    get().loadExpiredSessions();
  } catch (err) {
    // Never report "capacity reached" on a load failure. The user still
    // has MOR staked; we just couldn't talk to the backend. Honest
    // messaging here, per SESSION-SYNC-MISMATCH.md.
    const msg =
      err instanceof Error
        ? err.message
        : "Unable to load sessions, retrying...";
    set({
      error: msg,
      loading: false,
      initialized: true,
      chainHealth: "down",
    });
  }
}
