export interface WebSource {
  title?: string;
  url: string;
  snippet?: string;
}

export interface Message {
  id: string;
  role: "user" | "assistant";
  content: string;
  model?: string;
  latencyMs?: number;
  isStreaming?: boolean;
  thinking?: string;
  images?: string[];
  videos?: string[];
  tokens?: { prompt: number; completion: number; total: number };
  rawRequest?: unknown;
  rawResponse?: unknown;
  sources?: WebSource[];
  stopped?: boolean;
  streamStartedAt?: number;
  meta?: {
    sessionId?: string;
    bidId?: string;
    provider?: string;
    stake?: string;
    laneIndex?: number;
  };
}
