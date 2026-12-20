/**
 * Pistachio - Sessions API Client
 *
 * Session CRUD, lane status, and plan management.
 * Sessions are the source of truth from blockchain via the SDK.
 */

import type { ApiResponse, SessionInfo, LaneStatus } from "../../types";
import { fetchApi } from "./base";
import type {
  SdkHealthResponse,
  SdkSessionEntry,
  SdkLanesResponse,
  PlanStatus,
  PlanInput,
  PlanTemplate,
  PlanLogEntry,
  CreateSessionResult,
  ExpiredSessionsResult,
  CloseExpiredResult,
} from "./sessions.types";

export type {
  SessionPoolEntry,
  SdkHealthResponse,
  SdkSessionEntry,
  SdkLanesResponse,
  PlanTarget,
  PlanLogEntry,
  PlanModelStatus,
  PlanStatus,
  PlanInput,
  PlanTemplate,
  CreateSessionResult,
  ExpiredSessionsResult,
  CloseExpiredResult,
} from "./sessions.types";

// ============================================================================
// Sessions API
// ============================================================================

export const sessionsApi = {
  /**
   * Get all sessions from the SDK's /api/sessions endpoint.
   * NO NORMALIZATION - returns exact blockchain data.
   */
  getAll: async (): Promise<ApiResponse<SessionInfo[]>> => {
    // Fetch directly from SDK /api/sessions - source of truth
    const sdkResult = await fetchApi<{
      sessions: SdkSessionEntry[];
      total: number;
    }>("/api/sessions");

    if (sdkResult.ok && sdkResult.data) {
      // Map to SessionInfo - NO normalization, exact data from blockchain
      const sessions: SessionInfo[] = sdkResult.data.sessions.map((s, idx) => ({
        id: s.sessionIds?.[0] || `session-${idx}`,
        model: s.model,
        modelId: s.modelId,
        sessions: s.sessions,
        status: "active" as const,
        lanes: s.sessions,
        // Prefer the authoritative "usable now" count from v0.11.9+. Older
        // gateways that don't send this field fall back to the raw live
        // count, matching previous behavior.
        lanesUsable: s.lanesUsable ?? s.sessions,
        cooldownRemainingSecs: s.cooldownRemainingSecs ?? 0,
        lanesInUse: s.lanesInUse ?? 0,
        stakeAmount: s.totalStakeMor
          ? `${s.totalStakeMor} MOR`
          : s.priceMorPerDay
            ? `${s.priceMorPerDay} MOR/day`
            : "?",
        expiresAt: s.expiresAt ? s.expiresAt * 1000 : Date.now(),
        provider: s.provider,
        providerFull: s.providerFull,
        providerEndpoint: s.providerEndpoint,
        providerBlocked: s.providerBlocked,
        source: s.source,
        sessionIds: s.sessionIds,
        sessionDetails: s.sessionDetails,
      }));

      // Sort by lanes (most first)
      sessions.sort((a, b) => b.lanes - a.lanes);

      return { ok: true, data: sessions };
    }

    return { ok: false, error: sdkResult.error || "Failed to fetch sessions" };
  },

  getTotal: async (): Promise<ApiResponse<number>> => {
    // Use SDK health endpoint
    const healthResult = await fetchApi<SdkHealthResponse>("/health");
    if (healthResult.ok && healthResult.data?.sessionPool) {
      return { ok: true, data: healthResult.data.sessionPool.totalSessions };
    }

    // Fallback to SDK /sessions endpoint
    const sdkResult = await fetchApi<{
      sessions: Array<{ model: string; count: number }>;
      total: number;
    }>("/api/sessions");
    if (sdkResult.ok && sdkResult.data) {
      return { ok: true, data: sdkResult.data.total };
    }
    return {
      ok: false,
      error: healthResult.error || "Failed to fetch sessions",
    };
  },

  /**
   * Create a new staking session for a model.
   * Calls the SDK's POST /sessions endpoint which handles the full staking flow.
   */
  create: async (
    model: string,
    stake: number = 1,
  ): Promise<ApiResponse<CreateSessionResult>> => {
    // Use longer timeout - staking involves blockchain transactions
    return fetchApi("/api/sessions", {
      method: "POST",
      body: JSON.stringify({ model, stake }),
      timeout: 120000, // 2 minute timeout for blockchain ops
    });
  },

  close: (sessionId: string) =>
    fetchApi<{ success: boolean; sessionId: string; txHash: string }>(
      `/api/sessions/${sessionId}`,
      { method: "DELETE", timeout: 120000 },
    ),

  /**
   * Get expired sessions that can be reclaimed.
   * Uses longer timeout since it queries blockchain for session status.
   */
  getExpired: async (): Promise<ApiResponse<ExpiredSessionsResult>> => {
    return fetchApi("/api/sessions/expired", { timeout: 60000 }); // 60s for blockchain queries
  },

  /**
   * Close all expired sessions to reclaim MOR.
   * This calls the SDK which handles the blockchain transactions.
   */
  closeExpired: async (): Promise<ApiResponse<CloseExpiredResult>> => {
    return fetchApi("/api/sessions/close-expired", {
      method: "POST",
      timeout: 300000, // 5 minute timeout - closing many sessions can take time
    });
  },
};

// ============================================================================
// Lanes API (SDK-specific)
// ============================================================================

export const lanesApi = {
  getStatus: async (): Promise<ApiResponse<LaneStatus[]>> => {
    const result = await fetchApi<SdkLanesResponse>("/lanes");
    if (result.ok && result.data) {
      // Transform to per-model lane status
      const lanes: LaneStatus[] = result.data.available_models.map((model) => ({
        model,
        active: 0,
        available: 1,
        total: 1,
      }));
      return { ok: true, data: lanes };
    }
    return { ok: false, error: result.error || "Failed to fetch lane status" };
  },

  getSummary: async (): Promise<
    ApiResponse<{ active: number; max: number; availableModels: string[] }>
  > => {
    const result = await fetchApi<SdkLanesResponse>("/lanes");
    if (result.ok && result.data) {
      return {
        ok: true,
        data: {
          active: result.data.active,
          max: result.data.max,
          availableModels: result.data.available_models,
        },
      };
    }
    return { ok: false, error: result.error || "Failed to fetch lane status" };
  },
};

// ============================================================================
// Plan API (Stake Plans)
// ============================================================================

export const planApi = {
  /** Get current plan status (state, plan, model statuses, log) */
  getStatus: async (): Promise<ApiResponse<PlanStatus>> => {
    return fetchApi("/api/plan");
  },

  /** Set or replace the active plan */
  setPlan: async (
    plan: PlanInput,
  ): Promise<ApiResponse<{ ok: boolean; plan: string }>> => {
    return fetchApi("/api/plan", {
      method: "POST",
      body: JSON.stringify(plan),
    });
  },

  /** Start the plan manager tick loop */
  start: async (): Promise<ApiResponse<{ ok: boolean; state: string }>> => {
    return fetchApi("/api/plan/start", { method: "POST" });
  },

  /** Stop the plan manager */
  stop: async (): Promise<ApiResponse<{ ok: boolean; state: string }>> => {
    return fetchApi("/api/plan/stop", { method: "POST" });
  },

  /** Get built-in plan templates */
  getTemplates: async (): Promise<ApiResponse<PlanTemplate[]>> => {
    return fetchApi("/api/plan/templates");
  },

  /** Get plan manager log entries */
  getLog: async (
    limit = 100,
  ): Promise<
    ApiResponse<{
      entries: PlanLogEntry[];
      count: number;
    }>
  > => {
    return fetchApi(`/api/plan/log?limit=${limit}`);
  },
};
