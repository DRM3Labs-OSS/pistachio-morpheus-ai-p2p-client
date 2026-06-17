/**
 * Pistachio - Operations API Client
 *
 * Multi-step async work (reclaim, stake, close, withdraw, plan-switch) runs
 * as a background operation on the server, addressed by a ULID. The modal
 * opens keyed on that id and tails logs filtered by trace_id.
 */

import type { ApiResponse } from "../../types";
import { fetchApi } from "./base";

export type OperationKind =
  | "reclaim"
  | "close_single"
  | "withdraw_stakes"
  | "stake_session"
  | "plan_switch";

export type OperationStatus = "running" | "done" | "failed";

export interface OperationProgress {
  current: number;
  total: number;
}

export interface Operation {
  id: string;
  kind: OperationKind;
  status: OperationStatus;
  started_at: string;
  finished_at?: string;
  progress: OperationProgress;
  result?: Record<string, unknown>;
  error?: string;
}

export interface StartResponse {
  operation_id: string;
  status: "running";
}

export const operationsApi = {
  startReclaim: async (): Promise<ApiResponse<StartResponse>> => {
    return fetchApi("/admin/api/operations/reclaim", {
      method: "POST",
      timeout: 15000,
    });
  },

  get: async (id: string): Promise<ApiResponse<Operation>> => {
    return fetchApi(`/admin/api/operations/${id}`, { timeout: 10000 });
  },

  listActive: async (): Promise<ApiResponse<{ active: Operation[] }>> => {
    return fetchApi("/admin/api/operations", { timeout: 10000 });
  },
};
