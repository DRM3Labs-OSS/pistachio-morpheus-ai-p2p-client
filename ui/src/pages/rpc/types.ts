// ── Wire shapes (mirror src/routes/rpc.rs) ─────────────────────────

export type RpcCapability =
  | "eth_call"
  | "eth_get_logs"
  | "eth_block_number"
  | "eth_chain_id"
  | "eth_get_balance"
  | "eth_get_transaction_receipt"
  | "eth_get_transaction_count"
  | "eth_send_raw_transaction"
  | "eth_estimate_gas"
  | "eth_gas_price"
  | "subscribe"
  | { other: string };

export interface EndpointView {
  url: string;
  label?: string | null;
  priority: number;
  capabilities: RpcCapability[];
  max_rps?: number | null;
}

export interface GetResponse {
  endpoints: EndpointView[];
  source: "store" | "env" | "default";
  env_source?: "BASE_RPC_URLS" | null;
  hidden?: boolean;
  hidden_message?: string;
}

export interface TestResponse {
  ok: boolean;
  chain_id?: string | null;
  block_number?: string | null;
  latency_ms: number;
  error?: string | null;
}

export interface EndpointStatsEntry {
  endpoint: string;
  total: number;
  ok: number;
  errors: number;
  error_pct: number;
  avg_latency_ms: number;
  last_seen: number;
}

export interface RpcCallEntry {
  ts: number;
  method: string;
  rpc_method: string;
  endpoint: string;
  latency_ms: number;
  request_bytes: number;
  response_bytes: number;
  ok: boolean;
  error?: string;
}

export interface LogPage {
  entries: RpcCallEntry[];
  total: number;
  offset: number;
  limit: number;
}
