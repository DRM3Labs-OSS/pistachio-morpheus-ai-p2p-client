/**
 * Pistachio - Sessions API Types
 *
 * Internal SDK wire types and the response payload shapes used by the
 * sessions / lanes / plan API clients. Split out of sessions.ts to keep
 * the client logic readable.
 */

// ============================================================================
// Sessions API wire types
// ============================================================================

/**
 * Session pool entry from SDK health endpoint.
 */
export interface SessionPoolEntry {
  model: string; // Model ID like "llama-3.3-70b" or "llama-3.3-70b:web"
  total: number;
  available: number;
  inUse: number;
}

export interface SdkHealthResponse {
  status: string;
  sessionPool: {
    totalSessions: number;
    totalAvailable: number;
    totalInUse: number;
  };
  sessionPoolByModel: SessionPoolEntry[];
}

/**
 * SDK session response - exact blockchain data
 */
export interface SdkSessionEntry {
  model: string;
  modelId: string;
  sessions: number;
  /** Lanes inference would accept right now — excludes in_use, cooldown,
   *  no-endpoint. Added in v0.11.9; falls back to `sessions` when a
   *  pre-v0.11.9 gateway is serving this page. */
  lanesUsable?: number;
  /** Live in-flight lanes currently serving inference requests. */
  lanesInUse?: number;
  /** Seconds until the earliest in-cooldown session becomes usable. 0 if
   *  none are in cooldown. Added in v0.11.9. */
  cooldownRemainingSecs?: number;
  sessionIds?: string[];
  sessionDetails?: Array<{
    sessionId: string;
    stakeMor: string;
    openedAt: number;
    expiresAt: number;
  }>;
  pricePerSecond?: string;
  priceMorPerDay?: string;
  provider?: string;
  providerFull?: string;
  providerEndpoint?: string;
  providerBlocked?: boolean;
  status?: string;
  source?: "local" | "cached";
  expiresAt?: number;
  latestExpiresAt?: number;
  totalStakeMor?: string;
}

// ============================================================================
// Lanes API wire types
// ============================================================================

// SDK lanes format: { active, max, available_models }
export interface SdkLanesResponse {
  active: number;
  max: number;
  available_models: string[];
}

// ============================================================================
// Plan API payload types
// ============================================================================

export interface PlanTarget {
  modelId: string;
  displayName: string;
  targetSessions: number;
  morPerSession: number;
  priority: number;
}

export interface PlanLogEntry {
  timestamp: number;
  action: string;
  modelId: string;
  displayName: string;
  message: string;
  morAmount: number | null;
  success: boolean;
  error?: string;
  txHash?: string;
}

export interface PlanModelStatus {
  modelId: string;
  displayName: string;
  priority: number;
  targetSessions: number;
  actualSessions: number;
  delta: number;
  morCommitted: number;
  morPerSession: number;
  morNeeded: number;
  earliestExpiry: number | null;
  nextAction: string | null;
  failureCount: number;
  paused: boolean;
}

export interface PlanStatus {
  state: string;
  plan: {
    id: string;
    name: string;
    targets: PlanTarget[];
  } | null;
  modelStatuses: PlanModelStatus[];
  log: PlanLogEntry[];
  lastTickAt: number;
  nextTickAt: number;
  tickIntervalMs: number;
}

export interface PlanInput {
  id: string;
  name: string;
  targets: PlanTarget[];
}

export interface PlanTemplate {
  id: string;
  name: string;
  description: string;
  targets: PlanTarget[];
}

// ============================================================================
// Session command response payloads
// ============================================================================

export interface CreateSessionResult {
  success: boolean;
  sessionId: string;
  model: string;
  stake: number;
  provider: string;
}

export interface ExpiredSessionsResult {
  expired: Array<{
    sessionId: string;
    modelId: string;
    modelName: string;
    stakeMor: string;
    expiredHoursAgo: number;
    source?: "receipt" | "chain" | "chain_only";
  }>;
  count: number;
  totalReclaimableMor: string;
  message: string;
}

export interface CloseExpiredResult {
  closed: Array<{ sessionId: string; stakeMor: string; txHash: string }>;
  failed: Array<{ sessionId: string; stakeMor: string; error: string }>;
  closedCount: number;
  failedCount: number;
  totalReclaimedMor: string;
  message: string;
}
