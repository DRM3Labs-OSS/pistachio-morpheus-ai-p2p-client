/**
 * DataStore state shape. Extracted from dataStore.ts so the store file stays
 * focused on the zustand wiring. Re-exported from dataStore.ts for callers.
 */

import type { ModelPricing, AuthInfo, SdkStatus } from "../api/client";
import type { ModelSpec, SessionInfo, WalletInfo } from "../types";
import type {
  ExpiredSessionEntry,
  BootstrapResponse,
  CacheStatus,
  ContextProbeState,
  chainHealth,
} from "./dataStore.helpers";

export interface DataState {
  // Data
  models: ModelSpec[];
  sessions: SessionInfo[];
  wallet: WalletInfo | null;
  chainAccounting: import("../lib/morBuckets").chainAccounting | null;
  health: {
    status: string;
    version: string;
    cache?: CacheStatus;
    extended?: CacheStatus;
  } | null;
  pricing: ModelPricing[];

  // State
  initialized: boolean;
  loading: boolean;
  lastRefresh: number;
  lastPricingRefresh: number;
  error: string | null;

  /** "Has the sessions list arrived at least once?" Flipped true the first
   *  time `refreshSessions` / `refresh` / `forceRefresh` / `initialize`
   *  resolves, success or error, and never walked back to false. Skeleton
   *  rendering in Dashboard / Wallet reads this directly so a cold boot
   *  never flashes "0 MOR staked" before real numbers arrive. */
  sessionsHydrated: boolean;

  /** Same shape for the `/admin/api/sessions/expired` list. Flipped true
   *  the first time `loadExpiredSessions` resolves. Gates the Claimable
   *  tile / card so we never render an authoritative zero before the
   *  endpoint has been called. */
  expiredHydrated: boolean;

  // chain status
  chainHealth: chainHealth;
  chainUrl: string;
  chainLatencyMs: number;
  chainSlowCount: number; // Track consecutive slow responses

  // Auth / Role
  auth: AuthInfo | null;
  viewMode: "admin" | "inference";

  // SDK status (wallet/API key configuration)
  sdkStatus: SdkStatus | null;

  // Computed - lanes come from sessions API (blockchain source of truth)
  modelsWithLanes: ModelSpec[];
  totalLanes: number;
  stakedModelCount: number;

  // Auto-reclaim preference (ON by default)
  autoReclaimEnabled: boolean;

  // Expired/claimable sessions — moved out of Sessions.tsx local state so
  expiredSessions: ExpiredSessionEntry[];
  expiredReclaimableMor: string;

  // banner is visible even if the user never opened the reclaim modal.

  // Context probe state (persists across navigation)
  contextProbe: ContextProbeState;
  setContextProbe: (
    updater:
      | ContextProbeState
      | ((prev: ContextProbeState) => ContextProbeState),
  ) => void;

  // Actions
  setViewMode: (mode: "admin" | "inference") => void;
  initialize: () => Promise<void>;
  /** Initialize from a single bootstrap response (replaces 6+ parallel fetches). */
  initializeFromBootstrap: (bootstrap: BootstrapResponse) => void;
  refresh: () => Promise<void>;
  forceRefresh: () => Promise<void>; // Bypasses throttle - use after mutations
  refreshSessions: () => Promise<void>;
  refreshPricing: () => Promise<void>;
  refreshWallet: () => Promise<void>;
  addLaneToModel: (modelId: string) => void;

  /** Reload the expired-sessions list from /api/sessions/expired. */
  loadExpiredSessions: () => Promise<void>;

  /** Single authoritative apply after a mutating operation finishes.
   *  Replaces the old Promise.all([loadExpiredSessions, forceRefresh, refreshWallet])
   *  dance that raced chain. Values not supplied are left unchanged. */
  applyAuthoritativeState: (snap: {
    wallet?: Partial<WalletInfo>;
    expired?: {
      list: ExpiredSessionEntry[];
      totalReclaimableMor?: string;
      totalExpiredMor?: string;
    };
    sessions?: SessionInfo[];
  }) => void;
}
