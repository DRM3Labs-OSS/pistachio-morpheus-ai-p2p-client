// ============================================================================
// Session / Lane / Dashboard Types (MOR-specific)
// ============================================================================

import type { CircuitStats } from "./circuit";

/** Provider availability - indicates if provider is reachable */
export type ProviderAvailability =
  | "available"
  | "provider_offline"
  | "no_endpoint"
  | "no_session"
  | "blocked";

export interface SessionInfo {
  id: string;
  /** Display name (may be truncated hex ID if name lookup failed) */
  model: string;
  /** Full hex model ID (0x...) - use this for matching, not model */
  modelId: string;
  /** Number of sessions (same as lanes) */
  sessions?: number;
  status: "active" | "expired" | "pending";
  lanes: number;
  lanesInUse: number;
  /** Lanes inference would accept right now (excludes in_use, cooldown,
   *  no-endpoint). Source of truth for the "is this model selectable"
   *  decision in the chat model picker. Falls back to `lanes` on older
   *  gateways. Added in v0.11.9. */
  lanesUsable?: number;
  /** Seconds until the earliest cooldown session becomes usable. Zero if
   *  no sessions are currently in the post-stake 30s sync window. */
  cooldownRemainingSecs?: number;
  createdAt?: number;
  expiresAt: number;
  stakeAmount: string;
  /** Transaction hash for blockchain link (if available) */
  txHash?: string;
  /** Provider address (shortened) */
  provider?: string;
  /** Provider address (full) */
  providerFull?: string;
  /** Provider endpoint URL */
  providerEndpoint?: string;
  /** Whether provider is blocked (known non-responsive) */
  providerBlocked?: boolean;
  /** Provider availability status */
  providerAvailability?: ProviderAvailability;
  /** Data source: "local" = on-chain confirmed but pending cache sync, "cached" = fully synced */
  source?: "local" | "cached";
  /** Real blockchain session IDs for this model group */
  sessionIds?: string[];
  /** Per-session details (stake, start time, expiry) */
  sessionDetails?: Array<{
    sessionId: string;
    stakeMor: string;
    openedAt: number;
    expiresAt: number;
  }>;
}

export interface LaneStatus {
  model: string;
  total: number;
  available: number;
  active?: number;
  inUse?: number;
}

// ============================================================================
// Dispatch Types
// ============================================================================

export interface DispatchStats {
  pending: number;
  active: number;
  completed: number;
  failed: number;
  totalLatencyMs: number;
  avgLatencyMs: number;
}

// ============================================================================
// Dashboard Types
// ============================================================================

export interface DashboardStats {
  dispatch: DispatchStats;
  circuits: CircuitStats;
  sessions: SessionInfo[];
  lanes: LaneStatus[];
}
