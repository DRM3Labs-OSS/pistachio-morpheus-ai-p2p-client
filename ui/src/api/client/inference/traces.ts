/**
 * Traces API — inference request history and stats
 */

import { fetchApi } from "../base";

export interface Trace {
  id: string;
  timestamp: number;
  model: string;
  prompt: string;
  promptTokens: number;
  completionTokens: number;
  totalTokens: number;
  latencyMs: number;
  status: "success" | "error";
  error?: string;
  streaming: boolean;
  finishReason?: string;
}

export interface TraceSummary {
  total: number;
  success: number;
  errors: number;
  avgLatencyMs: number;
  p50LatencyMs: number;
  p95LatencyMs: number;
  totalTokens: number;
}

export interface TracesResponse {
  traces: Trace[];
  summary: TraceSummary;
}

export const tracesApi = {
  getAll: (options?: {
    limit?: number;
    status?: "success" | "error";
    model?: string;
  }) =>
    fetchApi<TracesResponse>(
      `/traces${
        options
          ? `?${new URLSearchParams(
              Object.entries(options)
                .filter(([, v]) => v !== undefined)
                .map(([k, v]) => [k, String(v)]),
            ).toString()}`
          : ""
      }`,
    ),

  clear: () => fetchApi<{ success: boolean }>("/traces", { method: "DELETE" }),
};
