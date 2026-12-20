/**
 * PlanStore constants, default plan, matching helpers, and state shape.
 * Extracted from planStore.ts so the store file stays focused on wiring.
 */

import type {
  StakePlan,
  PlanModelTarget,
  ManagerLogEntry,
  ManagerState,
  ModelPlanStatus,
  RenewalItem,
  AllocationMode,
} from "../types";

// Renewal lead: start renewing when 15% of session time remains
export const RENEWAL_LEAD_FRACTION = 0.15;
// Min 60s before expiry regardless of session length
export const MIN_RENEWAL_LEAD_MS = 60_000;
// Stagger: minimum ms between session create calls
export const STAGGER_MS = 45_000;
// Max log entries
export const MAX_LOG = 500;
// Max consecutive failures before pausing a model
export const MAX_FAILURES = 5;
// Backoff base ms
export const BACKOFF_BASE_MS = 30_000;

// Default starter plan — always available (live-verified DeepSeek / GLM / Qwen stack)
export const DEFAULT_PLAN: StakePlan = {
  id: "rob-mix",
  name: "Rob's Playbook",
  targets: [
    {
      modelId: "deepseek-v4-flash",
      displayName: "DeepSeek V4 Flash",
      targetSessions: 0,
      allocationPercent: 50,
      morPerSession: 3,
      minSessions: 1,
      priority: 1,
    },
    {
      modelId: "GLM 5.3 Flash",
      displayName: "GLM 5.3 Flash",
      targetSessions: 0,
      allocationPercent: 30,
      morPerSession: 3,
      minSessions: 1,
      priority: 2,
    },
    {
      modelId: "Qwen 3 Coder 30B",
      displayName: "Qwen 3 Coder 30B",
      targetSessions: 0,
      allocationPercent: 20,
      morPerSession: 3,
      minSessions: 1,
      priority: 3,
    },
  ],
  mode: "percentage",
  createdAt: Date.now(),
  updatedAt: Date.now(),
};

export function genId(): string {
  return `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

/** Normalize model name for matching: lowercase, spaces→hyphens, strip extra dashes */
export function normalizeForMatch(s: string): string {
  return (s || "")
    .toLowerCase()
    .replace(/[\s_]+/g, "-")
    .replace(/-+/g, "-");
}

/** Check if a session matches a plan target */
export function sessionMatchesTarget(
  session: { model: string; modelId: string },
  target: { modelId: string; displayName: string },
): boolean {
  const sNorm = normalizeForMatch(session.model);
  const tIdNorm = normalizeForMatch(target.modelId);
  const tNameNorm = normalizeForMatch(target.displayName);
  return (
    sNorm === tIdNorm || sNorm === tNameNorm || session.modelId === target.modelId
  );
}

/** A log entry as supplied to appendLog (id + timestamp filled in by the store). */
export type ManagerLogEntryInput = Omit<ManagerLogEntry, "id" | "timestamp">;

export interface FailureState {
  count: number;
  lastFailedAt: number;
  backoffUntil: number;
}

export interface PlanState {
  // Plans
  plans: StakePlan[];
  activePlanId: string | null;

  // Session Manager
  managerState: ManagerState;
  managerError: string | null;
  modelStatuses: ModelPlanStatus[];
  renewalQueue: RenewalItem[];
  log: ManagerLogEntry[];

  // Timing
  lastTickAt: number;
  nextTickAt: number;
  /** Per-model last create timestamp — stagger is per-model only */
  _lastCreatePerModel: Record<string, number>;
  tickIntervalMs: number;

  // Internal
  _failures: Record<string, FailureState>;
  _tickHandle: ReturnType<typeof setInterval> | null;
  _actionInProgress: boolean;
  /** Pending creates not yet confirmed by cache — prevents duplicate staking */
  _pendingCreates: Record<string, { count: number; createdAt: number }>;

  // Plan CRUD
  createPlan: (
    name: string,
    targets: PlanModelTarget[],
    mode?: AllocationMode,
  ) => StakePlan;
  updatePlan: (
    id: string,
    updates: Partial<Pick<StakePlan, "name" | "targets" | "mode">>,
  ) => void;
  deletePlan: (id: string) => void;
  setActivePlan: (id: string | null) => void;

  // Session manager control
  startManager: () => void;
  pauseManager: () => void;
  stopManager: () => void;
  acknowledgeModelError: (modelId: string) => void;

  // Session manager internals
  tick: () => Promise<void>;
  computeStatuses: () => ModelPlanStatus[];
  buildRenewalQueue: (statuses: ModelPlanStatus[]) => RenewalItem[];
  appendLog: (entry: Omit<ManagerLogEntry, "id" | "timestamp">) => void;
}

export type PlanSet = (
  partial: Partial<PlanState> | ((state: PlanState) => Partial<PlanState>),
) => void;
export type PlanGet = () => PlanState;
