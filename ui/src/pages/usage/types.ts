export interface UsageData {
  today: { requests: number; tokens: number; errors: number };
  all_time: { requests: number; tokens: number };
  by_key: {
    key_id: string;
    name: string;
    requests: number;
    tokens: number;
    avg_latency_ms: number;
    errors: number;
    last_used: string | null;
  }[];
  by_model: { model: string; requests: number; tokens: number }[];
  by_source?: {
    source: string;
    requests: number;
    tokens: number;
    avg_latency_ms: number;
  }[];
}
