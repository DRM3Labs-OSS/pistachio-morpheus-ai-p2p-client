/**
 * Circuit Breaker + Dispatch APIs
 */

import type {
  ApiResponse,
  CircuitBreakerState,
  CircuitStats,
  DispatchStats,
} from "../../../types";
import { fetchApi } from "../base";

interface CircuitApiResponse {
  circuits: Array<CircuitBreakerState & { key: string }>;
  summary: { total: number; closed: number; open: number; halfOpen: number };
}

export const circuitsApi = {
  getStats: async (): Promise<ApiResponse<CircuitStats>> => {
    const result = await fetchApi<CircuitApiResponse>("/api/stats/circuits");
    if (result.ok && result.data) {
      return {
        ok: true,
        data: {
          total: result.data.summary.total,
          closed: result.data.summary.closed,
          open: result.data.summary.open,
          halfOpen: result.data.summary.halfOpen,
        },
      };
    }
    return {
      ok: false,
      error: result.error || "Failed to fetch circuit stats",
    };
  },

  getAll: async (): Promise<
    ApiResponse<Record<string, CircuitBreakerState>>
  > => {
    const result = await fetchApi<CircuitApiResponse>("/api/stats/circuits");
    if (result.ok && result.data) {
      const record: Record<string, CircuitBreakerState> = {};
      for (const circuit of result.data.circuits) {
        record[circuit.key] = {
          state: circuit.state as CircuitBreakerState["state"],
          failures: circuit.failures,
          successes: circuit.successes,
          lastFailure: circuit.lastFailure,
          lastSuccess: circuit.lastSuccess,
          openedAt: circuit.openedAt,
        };
      }
      return { ok: true, data: record };
    }
    return { ok: false, error: result.error || "Failed to fetch circuits" };
  },
};

export const dispatchApi = {
  getStats: () => fetchApi<DispatchStats>("/api/dispatch/stats"),
};
