/**
 * RuntimeStore - Centralized In-Memory State
 *
 * All session data lives here. This makes it easy to:
 * - Add persistence (localStorage, IndexedDB) later
 * - Export/import state
 * - Track memory usage
 * - Debug state issues
 */

import { create } from "zustand";
import type { Conversation, ChatSettings } from "../types";

// ============================================================================
// Provider Stats
// ============================================================================

export interface ProviderCallStats {
  provider: string;
  total: number;
  success: number;
  failed: number;
  lastCallAt: number | null;
  totalTokensIn: number;
  totalTokensOut: number;
  avgLatencyMs: number;
}

// ============================================================================
// Runtime Store State
// ============================================================================

interface RuntimeState {
  // Conversations
  conversations: Conversation[];
  activeConversationId: string | null;

  // Settings
  settings: ChatSettings;
  selectedProvider: string;

  // Provider stats (aggregated from API calls)
  providerStats: Record<string, ProviderCallStats>;

  // Memory info
  getMemoryStats: () => {
    conversationCount: number;
    totalMessages: number;
    providerCount: number;
    totalApiCalls: number;
  };

  // Actions - Conversations
  addConversation: (conv: Conversation) => void;
  updateConversation: (id: string, updates: Partial<Conversation>) => void;
  deleteConversation: (id: string) => void;
  setActiveConversation: (id: string | null) => void;
  clearAllConversations: () => void;

  // Actions - Settings
  updateSettings: (updates: Partial<ChatSettings>) => void;
  setSelectedProvider: (provider: string) => void;

  // Actions - Provider Stats
  recordProviderCall: (
    provider: string,
    success: boolean,
    tokensIn: number,
    tokensOut: number,
    latencyMs: number,
  ) => void;
  resetProviderStats: () => void;
}

// ============================================================================
// Default Settings
// ============================================================================

const defaultSettings: ChatSettings = {
  model: null,
  temperature: 0.7,
  maxTokens: 2048,
  showThinking: true,
  systemPrompt: "",
};

// ============================================================================
// Store Implementation
// ============================================================================

export const useRuntimeStore = create<RuntimeState>((set, get) => ({
  // Initial state
  conversations: [],
  activeConversationId: null,
  settings: defaultSettings,
  selectedProvider: "",
  providerStats: {},

  // Memory stats
  getMemoryStats: () => {
    const state = get();
    const totalMessages = state.conversations.reduce(
      (sum, c) => sum + c.messages.length,
      0,
    );
    const totalApiCalls = Object.values(state.providerStats).reduce(
      (sum, p) => sum + p.total,
      0,
    );
    return {
      conversationCount: state.conversations.length,
      totalMessages,
      providerCount: Object.keys(state.providerStats).length,
      totalApiCalls,
    };
  },

  // Conversation actions
  addConversation: (conv) =>
    set((state) => ({
      conversations: [conv, ...state.conversations],
    })),

  updateConversation: (id, updates) =>
    set((state) => ({
      conversations: state.conversations.map((c) =>
        c.id === id ? { ...c, ...updates, updatedAt: Date.now() } : c,
      ),
    })),

  deleteConversation: (id) =>
    set((state) => ({
      conversations: state.conversations.filter((c) => c.id !== id),
      activeConversationId:
        state.activeConversationId === id ? null : state.activeConversationId,
    })),

  setActiveConversation: (id) => set({ activeConversationId: id }),

  clearAllConversations: () =>
    set({ conversations: [], activeConversationId: null }),

  // Settings actions
  updateSettings: (updates) =>
    set((state) => ({
      settings: { ...state.settings, ...updates },
    })),

  setSelectedProvider: (provider) => set({ selectedProvider: provider }),

  // Provider stats actions
  recordProviderCall: (provider, success, tokensIn, tokensOut, latencyMs) =>
    set((state) => {
      const existing = state.providerStats[provider] ?? {
        provider,
        total: 0,
        success: 0,
        failed: 0,
        lastCallAt: null,
        totalTokensIn: 0,
        totalTokensOut: 0,
        avgLatencyMs: 0,
      };

      const newTotal = existing.total + 1;
      const newAvgLatency =
        (existing.avgLatencyMs * existing.total + latencyMs) / newTotal;

      return {
        providerStats: {
          ...state.providerStats,
          [provider]: {
            ...existing,
            total: newTotal,
            success: success ? existing.success + 1 : existing.success,
            failed: success ? existing.failed : existing.failed + 1,
            lastCallAt: Date.now(),
            totalTokensIn: existing.totalTokensIn + tokensIn,
            totalTokensOut: existing.totalTokensOut + tokensOut,
            avgLatencyMs: newAvgLatency,
          },
        },
      };
    }),

  resetProviderStats: () => set({ providerStats: {} }),
}));

// ============================================================================
// Utility Hooks
// ============================================================================

export function useActiveConversation() {
  return useRuntimeStore((state) => {
    if (!state.activeConversationId) return null;
    return (
      state.conversations.find((c) => c.id === state.activeConversationId) ??
      null
    );
  });
}

export function useConversationMessages() {
  return useRuntimeStore((state) => {
    if (!state.activeConversationId) return [];
    const conv = state.conversations.find(
      (c) => c.id === state.activeConversationId,
    );
    return conv?.messages ?? [];
  });
}
