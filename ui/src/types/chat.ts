// ============================================================================
// Chat Types
// ============================================================================

export interface ChatMessage {
  id: string;
  role: "system" | "user" | "assistant";
  content: string;
  thinking?: string | null;
  timestamp: number;
  model?: {
    id: string;
    provider: string;
    displayName: string;
  };
  usage?: {
    promptTokens: number;
    completionTokens: number;
    totalTokens: number;
  };
  latencyMs?: number;
  isStreaming?: boolean;
  rawRequest?: {
    messages: Array<{ role: string; content: string }>;
    model?: string;
    temperature?: number;
    maxTokens?: number | string;
  };
  rawResponse?: Record<string, unknown>;
}

export interface ChatSettings {
  model: string | null;
  temperature: number;
  maxTokens: number | null;
  showThinking: boolean;
  systemPrompt: string;
}

export interface Conversation {
  id: string;
  title: string;
  messages: ChatMessage[];
  settings: ChatSettings;
  createdAt: number;
  updatedAt: number;
}

// ============================================================================
// SSE Event Types
// ============================================================================

export type SSEEvent =
  | { type: "thinking"; content: string }
  | { type: "content"; content: string }
  | { type: "media"; images?: string[]; videos?: string[] }
  | {
      type: "usage";
      promptTokens: number;
      completionTokens: number;
      totalTokens: number;
    }
  | {
      type: "model";
      id: string;
      provider: string;
      displayName: string;
    }
  | { type: "raw"; response: Record<string, unknown> }
  | {
      type: "meta";
      pistachio: {
        session_id?: string;
        provider?: string;
        stake_mor?: string;
        model?: string;
        wallet?: string;
        trace_id?: string;
        latency_ms?: number;
      };
      usage?: {
        prompt_tokens: number;
        completion_tokens: number;
        total_tokens: number;
      };
    }
  | { type: "done"; finishReason: string }
  | { type: "error"; code: string; message: string };

// ============================================================================
// API Response Types
// ============================================================================

export interface ApiResponse<T> {
  ok: boolean;
  data?: T;
  error?: string;
}
