/**
 * In-Memory State Manager for Pistachio
 * Tracks API calls, routing decisions, and thread contexts
 */

import { create } from "zustand";
import { persist, createJSONStorage } from "zustand/middleware";

export interface ApiCallEntry {
  id: string;
  timestamp: number;
  type: "chat" | "models" | "providers" | "health" | "other";
  request: {
    endpoint: string;
    method: string;
    body?: Record<string, unknown>;
  };
  response: {
    status: number;
    data?: Record<string, unknown>;
    error?: string;
  };
  timing: {
    startTime: number;
    endTime: number;
    durationMs: number;
  };
  model?: {
    id: string;
    provider: string;
    displayName: string;
    costTier: "allotment" | "paid";
  };
  tokens?: {
    prompt: number;
    completion: number;
    total: number;
  };
}

export interface RoutingDecision {
  id: string;
  timestamp: number;
  intent: string;
  economics: string;
  selectedProvider: string;
  selectedModel: string;
  reason: string;
  alternativesConsidered: string[];
  escalated: boolean;
  escalationReason?: string;
}

export interface ThreadContext {
  id: string;
  title: string;
  createdAt: number;
  updatedAt: number;
  messageCount: number;
  totalTokensUsed: number;
  modelsUsed: string[];
  providersUsed: string[];
}

export interface MemoryStats {
  totalApiCalls: number;
  totalTokensUsed: number;
  callsByType: Record<string, number>;
  callsByProvider: Record<string, number>;
  averageLatencyMs: number;
  escalationCount: number;
  errorCount: number;
}

interface MemoryState {
  apiCalls: ApiCallEntry[];
  routingDecisions: RoutingDecision[];
  threadContexts: ThreadContext[];
  logApiCall: (call: Omit<ApiCallEntry, "id">) => void;
  logRoutingDecision: (decision: Omit<RoutingDecision, "id">) => void;
  updateThreadContext: (context: ThreadContext) => void;
  getStats: () => MemoryStats;
  clearAll: () => void;
  clearApiCalls: () => void;
  exportAsJson: () => string;
  exportAsCsv: () => string;
}

function generateId(): string {
  return `${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 9)}`;
}

export const useMemoryStore = create<MemoryState>()(
  persist(
    (set, get) => ({
      apiCalls: [],
      routingDecisions: [],
      threadContexts: [],

      logApiCall: (call) => {
        set((state) => ({
          apiCalls: [
            ...state.apiCalls.slice(-999),
            { ...call, id: generateId() },
          ],
        }));
      },

      logRoutingDecision: (decision) => {
        set((state) => ({
          routingDecisions: [
            ...state.routingDecisions.slice(-499),
            { ...decision, id: generateId() },
          ],
        }));
      },

      updateThreadContext: (context) => {
        set((state) => {
          const idx = state.threadContexts.findIndex(
            (t) => t.id === context.id,
          );
          if (idx >= 0) {
            const updated = [...state.threadContexts];
            updated[idx] = context;
            return { threadContexts: updated };
          }
          return { threadContexts: [...state.threadContexts, context] };
        });
      },

      getStats: () => {
        const state = get();
        const calls = state.apiCalls;
        const callsByType: Record<string, number> = {};
        const callsByProvider: Record<string, number> = {};
        let totalTokens = 0;
        let totalLatency = 0;
        let errorCount = 0;

        for (const call of calls) {
          callsByType[call.type] = (callsByType[call.type] || 0) + 1;
          if (call.model?.provider) {
            callsByProvider[call.model.provider] =
              (callsByProvider[call.model.provider] || 0) + 1;
          }
          if (call.tokens) totalTokens += call.tokens.total;
          totalLatency += call.timing.durationMs;
          if (call.response.error) errorCount++;
        }

        return {
          totalApiCalls: calls.length,
          totalTokensUsed: totalTokens,
          callsByType,
          callsByProvider,
          averageLatencyMs: calls.length > 0 ? totalLatency / calls.length : 0,
          escalationCount: state.routingDecisions.filter((d) => d.escalated)
            .length,
          errorCount,
        };
      },

      clearAll: () =>
        set({ apiCalls: [], routingDecisions: [], threadContexts: [] }),

      clearApiCalls: () => set({ apiCalls: [] }),

      exportAsJson: () => {
        const state = get();
        return JSON.stringify(
          {
            exportedAt: new Date().toISOString(),
            stats: state.getStats(),
            apiCalls: state.apiCalls,
            routingDecisions: state.routingDecisions,
            threadContexts: state.threadContexts,
          },
          null,
          2,
        );
      },

      exportAsCsv: () => {
        const state = get();
        const headers = [
          "timestamp",
          "type",
          "endpoint",
          "status",
          "provider",
          "model",
          "tokens",
          "latencyMs",
        ];
        const rows = state.apiCalls.map((call) => [
          new Date(call.timestamp).toISOString(),
          call.type,
          call.request.endpoint,
          call.response.status,
          call.model?.provider || "",
          call.model?.displayName || "",
          call.tokens?.total || "",
          call.timing.durationMs,
        ]);
        return [headers.join(","), ...rows.map((r) => r.join(","))].join("\n");
      },
    }),
    {
      name: "inference-conduit-memory",
      storage: createJSONStorage(() => localStorage),
      partialize: (state) => ({
        apiCalls: state.apiCalls.slice(-100),
        routingDecisions: state.routingDecisions.slice(-50),
        threadContexts: state.threadContexts,
      }),
    },
  ),
);
