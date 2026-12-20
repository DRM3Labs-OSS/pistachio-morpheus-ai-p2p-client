// ============================================================================
// Stake Plan Types
// ============================================================================

/** Allocation mode for stake plans */
export type AllocationMode = "fixed" | "percentage";

/** A single model target within a plan */
export interface PlanModelTarget {
  modelId: string;
  displayName: string;
  /** Used when mode=fixed (absolute session count) */
  targetSessions: number;
  /** Used when mode=percentage (0-100, determines target dynamically) */
  allocationPercent?: number;
  morPerSession: number;
  /** Lower = higher priority for renewals */
  priority: number;
  /** Minimum sessions to maintain even if percentage rounds to zero */
  minSessions?: number;
  /** Preferred provider address (omit or empty for auto/any) */
  provider?: string;
  /** Preferred provider endpoint URL */
  providerEndpoint?: string;
}

/** A saved stake plan */
export interface StakePlan {
  id: string;
  name: string;
  targets: PlanModelTarget[];
  /** Allocation mode: fixed (absolute counts) or percentage (dynamic) */
  mode?: AllocationMode;
  createdAt: number;
  updatedAt: number;
}

/** Plan template from SDK */
export interface PlanTemplate {
  id: string;
  name: string;
  description: string;
  targets: PlanModelTarget[];
  mode: AllocationMode;
}

/** Manager action types */
export type ManagerActionType =
  | "stake"
  | "reclaim"
  | "restake"
  | "skip"
  | "error";

/** A log entry from the session manager */
export interface ManagerLogEntry {
  id: string;
  timestamp: number;
  action: ManagerActionType;
  modelId: string;
  displayName: string;
  message: string;
  morAmount?: number;
  sessionId?: string;
  error?: string;
  success: boolean;
}

/** Per-model status computed by the session manager */
export interface ModelPlanStatus {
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
  latestExpiry: number | null;
  nextAction: ManagerActionType | null;
  nextActionAt: number | null;
  /** Consecutive failures for this model */
  failureCount: number;
  /** Whether session manager paused this model due to repeated failures */
  paused: boolean;
  /** Allocation mode for this model (from plan) */
  allocationMode?: AllocationMode;
  /** Percentage allocation (if mode=percentage) */
  allocationPercent?: number;
  /** Dynamically computed target (equals targetSessions, but explicit for percentage mode) */
  computedTarget?: number;
  /** MOR budget allocated to this model (for percentage mode) */
  budgetMor?: number;
  /** Configured minimum sessions */
  minSessions?: number;
  /** Maximum sessions wallet can afford */
  maxAffordable?: number;
}

/** Session manager state */
export type ManagerState = "idle" | "running" | "paused" | "error";

/** Priority queue item for renewal scheduling */
export interface RenewalItem {
  modelId: string;
  displayName: string;
  sessionId: string;
  expiresAt: number;
  morStaked: number;
  priority: number;
  /** When to start the renewal (before expiry) */
  renewAt: number;
}
