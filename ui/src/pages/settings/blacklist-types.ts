// ── Wire shapes + sort types for the model Blacklist ───────────────

export interface ProviderBid {
  model: string;
}
export interface Provider {
  address: string;
  endpoint: string;
  bids: ProviderBid[];
}
export interface MarketplaceData {
  providers: Provider[];
}

export interface HealthSummary {
  model: string;
  total_tests: number;
  alive_count: number;
  fail_count: number;
  success_rate: number;
  last_status: string | null;
}

export interface ModelInfo {
  id: string;
  lanes?: number;
}

export type SortKey = "model" | "sessions" | "health";
export type SortDir = "asc" | "desc";

export function parseHost(endpoint: string): string {
  try {
    const clean = endpoint.startsWith("http") ? endpoint : `http://${endpoint}`;
    return new URL(clean).hostname;
  } catch {
    return endpoint.split(":")[0] || endpoint;
  }
}
