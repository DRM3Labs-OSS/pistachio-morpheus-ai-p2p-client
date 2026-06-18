export interface Claim {
  claim_id: string;
  session_id: string;
  model_id: string;
  api_key_id: string;
  claimed_at: number;
  last_used_at: number;
  expires_at: number;
  idle_timeout_secs: number;
  requests_count: number;
  errors_count: number;
}

export interface ClaimEvent {
  id: number;
  ts: number;
  claim_id: string;
  session_id: string;
  api_key_id: string;
  event: string;
  detail: string | null;
}

export function timeAgo(ts: number): string {
  const diff = Date.now() / 1000 - ts;
  if (diff < 60) return `${Math.floor(diff)}s ago`;
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  return `${Math.floor(diff / 3600)}h ${Math.floor((diff % 3600) / 60)}m ago`;
}

export function timeLeft(ts: number): string {
  const diff = ts - Date.now() / 1000;
  if (diff <= 0) return "EXPIRED";
  if (diff < 60) return `${Math.floor(diff)}s`;
  if (diff < 3600) return `${Math.floor(diff / 60)}m`;
  return `${Math.floor(diff / 3600)}h ${Math.floor((diff % 3600) / 60)}m`;
}

export function tsStr(ts: number): string {
  const d = new Date(ts * 1000);
  return d.toLocaleTimeString("en-US", { hour12: false });
}

export const eventColor: Record<string, string> = {
  claimed: "text-green-400",
  released: "text-blue-400",
  idle_released: "text-amber-400",
  expired_released: "text-red-400",
};
