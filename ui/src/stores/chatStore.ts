/**
 * ChatStore — preserves chat thread + input state across route navigation.
 *
 * The previous implementation kept `messages`, `input`, and `selectedModel`
 * in `useState` inside `Chat.tsx`. That worked while the user stayed on /chat,
 * but navigating to any other page unmounted the component and wiped the
 * history — a confirmed UX bug (see master plan Workstream C, §C5).
 *
 * Fix pattern: move the data a page wants to survive unmount into a
 * module-scoped zustand store. Navigating away no longer touches it, and
 * navigating back is a pure read. We do NOT persist to localStorage
 * (Pistachio doctrine: no client-side secrets or state on disk that the
 * server can't reason about). State is in-memory only — survives navigation,
 * resets on full page reload.
 *
 * To wire the pattern in a page:
 *   1. Read the slice(s) you need from this store.
 *   2. Mutate via the setters rather than `setXxx` locals.
 *   3. On mount, re-fetch any *server-owned* data (sessions, wallet, etc.)
 *      from `/admin/api/*` via `dataStore`. That keeps truth server-side
 *      while this store holds purely client-side UI state.
 */

import { create } from "zustand";
import type { Message } from "../pages/chat/ChatMessageList";
import type { ChatSettings } from "../pages/chat/ChatSettingsPanel";

const DEFAULT_SETTINGS: ChatSettings = {
  temperature: 0.8,
  maxTokens: 0,
  timeoutSeconds: 120,
  systemPrompt: "",
  contextStrategy: "summarize",
  noEmoji: true,
  streaming: false,
};

interface ChatState {
  messages: Message[];
  input: string;
  selectedModel: string;
  settings: ChatSettings;
  sessionTokens: { prompt: number; completion: number; total: number };

  setMessages: (updater: Message[] | ((prev: Message[]) => Message[])) => void;
  appendMessage: (m: Message) => void;
  updateMessage: (id: string, patch: Partial<Message>) => void;
  setInput: (v: string) => void;
  setSelectedModel: (v: string) => void;
  setSettings: (
    updater: ChatSettings | ((prev: ChatSettings) => ChatSettings),
  ) => void;
  setSessionTokens: (v: {
    prompt: number;
    completion: number;
    total: number;
  }) => void;
  clear: () => void;
}

export const useChatStore = create<ChatState>((set) => ({
  messages: [],
  input: "",
  selectedModel: "",
  settings: DEFAULT_SETTINGS,
  sessionTokens: { prompt: 0, completion: 0, total: 0 },

  setMessages: (updater) =>
    set((s) => ({
      messages:
        typeof updater === "function"
          ? (updater as (prev: Message[]) => Message[])(s.messages)
          : updater,
    })),
  appendMessage: (m) => set((s) => ({ messages: [...s.messages, m] })),
  updateMessage: (id, patch) =>
    set((s) => ({
      messages: s.messages.map((m) => (m.id === id ? { ...m, ...patch } : m)),
    })),
  setInput: (v) => set({ input: v }),
  setSelectedModel: (v) => set({ selectedModel: v }),
  setSettings: (updater) =>
    set((s) => ({
      settings:
        typeof updater === "function"
          ? (updater as (prev: ChatSettings) => ChatSettings)(s.settings)
          : updater,
    })),
  setSessionTokens: (v) => set({ sessionTokens: v }),
  clear: () =>
    set({
      messages: [],
      sessionTokens: { prompt: 0, completion: 0, total: 0 },
    }),
}));

// Export the current selected model lazily — useful for pages that need to
// peek without subscribing.
export const getSelectedModel = () => useChatStore.getState().selectedModel;
