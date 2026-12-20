/**
 * Pure staking helpers shared by the New Session modal: the MarketProvider
 * shape, the MOR/duration conversion factor, duration presets, and the
 * human-readable duration formatter.
 */

export interface MarketProvider {
  address: string;
  endpoint: string;
  status?: string;
  statusNote?: string;
  bidCount: number;
  bids: Array<{
    bidId: string;
    model: string;
    priceMorPerDay: string;
  }>;
}

export const SECONDS_PER_MOR = 136;
export const STIPEND_FACTOR = 0.00315;
export const MIN_STAKE_MOR = 0.1;

/**
 * Compute real seconds per MOR from an on-chain bid's `priceMorPerDay`
 * (`duration = stake * 0.00315 * 86400 / priceMorPerDay`), falling back to
 * `SECONDS_PER_MOR` when no valid bid price is available.
 */
export function secondsPerMorForPrice(priceMorPerDay?: string | number): number {
  const rate =
    typeof priceMorPerDay === "number"
      ? priceMorPerDay
      : parseFloat(priceMorPerDay ?? "");
  if (!Number.isFinite(rate) || rate <= 0) return SECONDS_PER_MOR;
  return (STIPEND_FACTOR * 86400) / rate;
}

/** Format MOR stake cleanly (2 decimals for small stakes, integer for large). */
export function formatStakeInput(mor: number): string {
  if (mor < 10) return (Math.ceil(mor * 100) / 100).toFixed(2);
  if (mor < 100) return (Math.ceil(mor * 10) / 10).toFixed(1);
  return String(Math.ceil(mor));
}

export const DURATION_PRESETS = [
  { label: "10m", seconds: 600 },
  { label: "30m", seconds: 1800 },
  { label: "1 hr", seconds: 3600 },
  { label: "4 hrs", seconds: 14400 },
  { label: "24 hrs", seconds: 86400 },
];

export function formatDuration(secs: number): string {
  if (secs < 3600) return `${Math.round(secs / 60)}m`;
  if (secs < 86400) {
    const h = Math.floor(secs / 3600);
    const m = Math.round((secs % 3600) / 60);
    return m > 0 ? `${h}h ${m}m` : `${h}h`;
  }
  const d = Math.floor(secs / 86400);
  const h = Math.round((secs % 86400) / 3600);
  return h > 0 ? `${d}d ${h}h` : `${d}d`;
}

/** True when an error string indicates the API hasn't implemented the op. */
export function isNotImplementedError(msg: string): boolean {
  return (
    msg.includes("501") ||
    msg.includes("not yet implemented") ||
    msg.includes("Not Implemented")
  );
}

/** Unwrap a `{"error":"..."}` style API error string into a clean message. */
export function normalizeApiError(raw: string): string {
  try {
    const parsed = JSON.parse(raw);
    return parsed.error || parsed.message || raw;
  } catch {
    return raw
      .replace(/^\{"error":"/, "")
      .replace(/"\}$/, "")
      .replace(/\\"/g, '"');
  }
}

/** Human-readable "time remaining" for a session's absolute expiry (ms). */
export function formatExpiry(expiresAt: number): string {
  const now = Date.now();
  const diff = expiresAt - now;
  if (diff < 0) return "Expired";
  const days = Math.floor(diff / (1000 * 60 * 60 * 24));
  const hours = Math.floor((diff % (1000 * 60 * 60 * 24)) / (1000 * 60 * 60));
  const minutes = Math.floor((diff % (1000 * 60 * 60)) / (1000 * 60));
  if (days > 0) return `${days}d ${hours}h remaining`;
  if (hours > 0) return `${hours}h ${minutes}m remaining`;
  return `${minutes}m remaining`;
}
