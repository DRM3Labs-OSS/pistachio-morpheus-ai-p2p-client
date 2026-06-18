export interface HistogramRow {
  provider: string;
  model: string;
  total_tests: number;
  total_alive: number;
  total_failed: number;
  success_rate: number;
  avg_latency_ms: number | null;
  total_prompt_tokens: number;
  total_completion_tokens: number;
  first_tested_at: string;
  last_tested_at: string;
}

export interface DbStats {
  trace_count: number;
  timeseries_count: number;
  histogram_count: number;
  db_size_bytes: number;
}

export type SourceFilter = "all" | "chat";

export type SortKey =
  | "model"
  | "provider"
  | "total_tests"
  | "success_rate"
  | "avg_latency"
  | "first_tested"
  | "last_tested";
