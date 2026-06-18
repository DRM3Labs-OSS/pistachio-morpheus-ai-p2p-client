import { getGatewayKey } from "../../api/client";

/** Fetch with gateway auth header injected */
export function authFetch(url: string, opts?: RequestInit): Promise<Response> {
  const key = getGatewayKey();
  const headers: Record<string, string> = {
    "Content-Type": "application/json",
    ...((opts?.headers as Record<string, string>) || {}),
  };
  if (key) headers["Authorization"] = `Bearer ${key}`;
  return fetch(url, { ...opts, headers });
}

export function maskKey(key: string | undefined | null): string {
  if (!key || key.length < 12) return key || "No key";
  return key.slice(0, 8) + "..." + key.slice(-4);
}

export function timeAgo(ts: string | null): string {
  if (!ts) return "Never";
  const diff = Date.now() - new Date(ts + "Z").getTime();
  if (diff < 60000) return "Just now";
  if (diff < 3600000) return `${Math.floor(diff / 60000)}m ago`;
  if (diff < 86400000) return `${Math.floor(diff / 3600000)}h ago`;
  return `${Math.floor(diff / 86400000)}d ago`;
}
