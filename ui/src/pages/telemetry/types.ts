export interface TelemetryEvent {
  id: number;
  ts: number;
  event: string;
  model?: string;
  session_id?: string;
  provider?: string;
  provider_endpoint?: string;
  bid_id?: string;
  total_ms?: number;
  provider_ms?: number;
  connect_ms?: number;
  write_ms?: number;
  read_ms?: number;
  prompt_tokens?: number;
  completion_tokens?: number;
  finish_reason?: string;
  tx_hash?: string;
  stake_mor?: number;
  method?: string;
  request_bytes?: number;
  response_bytes?: number;
  response_type?: string;
  ok: boolean;
  error?: string;
  error_class?: string;
  source?: string;
  trace_id?: string;
  attempt?: number;
  version?: string;
}

export interface TelemetrySummary {
  total_events: number;
  total_inferences: number;
  total_opens: number;
  total_closes: number;
  success_rate: number;
  avg_latency_ms?: number;
  total_prompt_tokens: number;
  total_completion_tokens: number;
  providers_seen: number;
  models_seen: number;
  db_rows: number;
}

export type SortKey =
  | "ts"
  | "total_ms"
  | "provider_ms"
  | "prompt_tokens"
  | "completion_tokens"
  | "finish_reason"
  | "ok";

export type SortDir = "asc" | "desc";
