/**
 * Pistachio - Logs API Client
 *
 * REST and WebSocket log access for real-time monitoring.
 */

import type { ApiResponse } from "../../../types";
import { fetchApi } from "../base";

// ============================================================================
// Logs API (Real-time via WebSocket)
// ============================================================================

export type LogLevel = "trace" | "debug" | "info" | "warn" | "error";
export type LogCategory =
  | "session"
  | "provider"
  | "protocol"
  | "routing"
  | "inference"
  | "pricing"
  | "blockchain"
  | "crypto"
  | "system"
  | "api";

export interface LogEntry {
  id: string;
  timestamp: number;
  level: LogLevel;
  category: LogCategory;
  message: string;
  data?: Record<string, unknown>;
  source?: string;
  duration_ms?: number;
  /** Trace ID for correlating related log entries (e.g., all logs from one inference request) */
  trace_id?: string;
}

export const logsApi = {
  /** Get recent logs via REST */
  getRecent: async (): Promise<ApiResponse<LogEntry[]>> => {
    const result = await fetchApi<{ logs: LogEntry[]; count: number }>(
      "/api/logs",
    );
    if (result.ok && result.data) {
      return { ok: true, data: result.data.logs };
    }
    return { ok: false, error: result.error || "Failed to fetch logs" };
  },

  /** Get logs filtered by trace ID */
  getByTrace: async (traceId: string): Promise<ApiResponse<LogEntry[]>> => {
    const result = await fetchApi<{
      logs: LogEntry[];
      count: number;
      trace_id: string;
    }>(`/api/logs/trace/${traceId}`);
    if (result.ok && result.data) {
      return { ok: true, data: result.data.logs };
    }
    return { ok: false, error: result.error || "Failed to fetch trace logs" };
  },

  /** Create WebSocket connection for real-time logs */
  subscribe: (
    onLog: (entry: LogEntry) => void,
    onError?: (error: Event) => void,
    onClose?: () => void,
  ): WebSocket => {
    const protocol = window.location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(
      `${protocol}//${window.location.host}/admin/ws/logs`,
    );

    ws.onmessage = (event) => {
      try {
        const entry: LogEntry = JSON.parse(event.data);
        onLog(entry);
      } catch {
        // Ignore malformed messages
      }
    };

    ws.onerror = (event) => {
      onError?.(event);
    };

    ws.onclose = () => {
      onClose?.();
    };

    return ws;
  },
};
