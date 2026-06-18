/**
 * PlanStore - Stake plan management and session manager
 *
 * Plans define target staking state. The session manager loop maintains it:
 * - Creates sessions to reach target count per model
 * - Reclaims expired sessions
 * - Restakes before expiry (overlap strategy)
 * - Priority-ordered when MOR is insufficient for full plan
 *
 * One action per tick (10s). Blockchain ops take time, so staggering
 * prevents gas exhaustion and race conditions.
 *
 * NO localStorage. State lives in memory. Default plan is always available.
 *
 * The heavy logic lives in sibling modules:
 * - planStore.constants : constants, DEFAULT_PLAN, matching helpers, PlanState
 * - planStore.tick      : the session-manager tick (reclaim/withdraw/stake/restake)
 * - planStore.compute   : computeStatuses + buildRenewalQueue
 */

import { create } from "zustand";
import {
  DEFAULT_PLAN,
  MAX_LOG,
  genId,
  type ManagerLogEntryInput,
  type PlanState,
} from "./planStore.constants";
import { runTick } from "./planStore.tick";
import { computeStatuses, buildRenewalQueue } from "./planStore.compute";
import type { StakePlan, ManagerLogEntry } from "../types";

export type { PlanState } from "./planStore.constants";

export const usePlanStore = create<PlanState>((set, get) => ({
  plans: [DEFAULT_PLAN],
  activePlanId: DEFAULT_PLAN.id,
  managerState: "idle",
  managerError: null,
  modelStatuses: [],
  renewalQueue: [],
  log: [],
  lastTickAt: 0,
  nextTickAt: 0,
  _lastCreatePerModel: {},
  tickIntervalMs: 10_000,
  _failures: {},
  _tickHandle: null,
  _actionInProgress: false,
  _pendingCreates: {},

  // ── Plan CRUD ──────────────────────────────────────────────────────

  createPlan: (name, targets, mode = "fixed") => {
    const plan: StakePlan = {
      id: genId(),
      name,
      targets: targets.map((t, i) => ({ ...t, priority: t.priority || i + 1 })),
      mode,
      createdAt: Date.now(),
      updatedAt: Date.now(),
    };
    set((s) => ({ plans: [...s.plans, plan] }));
    return plan;
  },

  updatePlan: (id, updates) => {
    set((s) => ({
      plans: s.plans.map((p) =>
        p.id === id ? { ...p, ...updates, updatedAt: Date.now() } : p,
      ),
    }));
  },

  deletePlan: (id) => {
    const state = get();
    if (state.activePlanId === id && state.managerState === "running") {
      state.stopManager();
    }
    set((s) => ({
      plans: s.plans.filter((p) => p.id !== id),
      activePlanId: s.activePlanId === id ? null : s.activePlanId,
    }));
  },

  setActivePlan: (id) => {
    const state = get();
    if (state.managerState === "running") {
      state.stopManager();
    }
    set({
      activePlanId: id,
      _failures: {},
      modelStatuses: [],
      renewalQueue: [],
    });
  },

  // ── Session Manager Control ──────────────────────────────────────────

  startManager: () => {
    const state = get();
    if (state.managerState === "running") return;
    if (!state.activePlanId) {
      set({ managerError: "No active plan selected" });
      return;
    }

    const handle = setInterval(() => {
      const s = get();
      if (s.managerState === "running" && !s._actionInProgress) {
        s.tick();
      }
    }, state.tickIntervalMs);

    set({
      managerState: "running",
      managerError: null,
      _tickHandle: handle,
      nextTickAt: Date.now() + state.tickIntervalMs,
    });

    // Run first tick immediately
    get().tick();
  },

  pauseManager: () => {
    const state = get();
    if (state._tickHandle) {
      clearInterval(state._tickHandle);
    }
    set({ managerState: "paused", _tickHandle: null });
  },

  stopManager: () => {
    const state = get();
    if (state._tickHandle) {
      clearInterval(state._tickHandle);
    }
    set({
      managerState: "idle",
      _tickHandle: null,
      _actionInProgress: false,
      _failures: {},
      _pendingCreates: {},
      modelStatuses: [],
      renewalQueue: [],
    });
  },

  acknowledgeModelError: (modelId) => {
    set((s) => {
      const failures = { ...s._failures };
      delete failures[modelId];
      return { _failures: failures };
    });
  },

  // ── Session Manager Internals (delegated to sibling modules) ─────────

  tick: () => runTick(set, get),
  computeStatuses: () => computeStatuses(get),
  buildRenewalQueue: (statuses) => buildRenewalQueue(statuses),

  // ── Logging ────────────────────────────────────────────────────────

  appendLog: (entry: ManagerLogEntryInput) => {
    const full: ManagerLogEntry = {
      ...entry,
      id: genId(),
      timestamp: Date.now(),
    };
    set((s) => ({
      log: [full, ...s.log].slice(0, MAX_LOG),
    }));
  },
}));
