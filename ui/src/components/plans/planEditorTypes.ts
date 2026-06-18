/** Shared types for the PlanEditor and its sub-components. */

/** Provider from marketplace API */
export interface MarketProvider {
  address: string;
  endpoint: string;
  bids: Array<{ bidId: string; model: string; priceMorPerDay: string }>;
}

export type DropdownOpt = {
  value: string;
  label: string;
  description?: string;
};

// Estimated duration per session: ~136s per MOR staked
export function estDuration(mor: number): string {
  const secs = mor * 136;
  if (secs < 60) return `${secs}s`;
  if (secs < 3600) return `${Math.round(secs / 60)}m`;
  return `${(secs / 3600).toFixed(1)}h`;
}
