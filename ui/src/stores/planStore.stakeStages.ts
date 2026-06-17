/**
 * PlanStore stake stages - the two heavy async actions a tick can take:
 * createStage (open a below-target session) and renewalStage (restake a due
 * session). Split out of planStore.tickStages purely for file size. Behavior
 * is unchanged.
 */

import { sessionsApi } from "../api/client";
import { useDataStore } from "./dataStore";
import type { ModelPlanStatus, RenewalItem } from "../types";
import {
  STAGGER_MS,
  MAX_FAILURES,
  sessionMatchesTarget,
  type FailureState,
  type PlanSet,
  type PlanGet,
} from "./planStore.constants";
import { bumpFailure, recordCreate } from "./planStore.tickStages";

/** 3c. Create one below-target session (priority order). Always returns. */
export async function createStage(
  set: PlanSet,
  get: PlanGet,
  sorted: ModelPlanStatus[],
  walletBalance: number,
  failures: Record<string, FailureState>,
  now: number,
): Promise<void> {
  const state = get();
  for (const ms of sorted) {
    if (ms.delta <= 0) continue; // At or above target — skip
    if (ms.paused) continue;

    const f = failures[ms.modelId];
    if (f && f.backoffUntil > now) continue;

    const target = state.plans
      .find((p) => p.id === state.activePlanId)
      ?.targets.find((t) => t.modelId === ms.modelId);
    if (!target) continue;

    if (walletBalance < target.morPerSession) {
      get().appendLog({
        action: "skip",
        modelId: ms.modelId,
        displayName: ms.displayName,
        message: `Insufficient MOR (have ${walletBalance.toFixed(2)}, need ${target.morPerSession})`,
        success: false,
      });
      continue;
    }

    const lastCreateForThisModel = get()._lastCreatePerModel[ms.modelId] || 0;
    if (now - lastCreateForThisModel < STAGGER_MS) continue;

    get().appendLog({
      action: "stake",
      modelId: ms.modelId,
      displayName: ms.displayName,
      message: `Creating session: ${target.morPerSession} MOR (${ms.actualSessions}/${ms.targetSessions} sessions)`,
      morAmount: target.morPerSession,
      success: true,
    });

    const createResult = await sessionsApi
      .create(ms.modelId, target.morPerSession)
      .catch((e) => ({ ok: false as const, error: e.message }));

    if (createResult.ok) {
      recordCreate(set, ms.modelId);
      delete failures[ms.modelId];
      set({ _failures: failures });

      get().appendLog({
        action: "stake",
        modelId: ms.modelId,
        displayName: ms.displayName,
        message: `Session created successfully`,
        morAmount: target.morPerSession,
        sessionId: createResult.data?.sessionId,
        success: true,
      });
      await useDataStore.getState().forceRefresh();

      const updatedSessions = useDataStore.getState().sessions;
      const updatedCount = updatedSessions
        .filter((s) => sessionMatchesTarget(s, target))
        .reduce((sum, s) => sum + s.lanes, 0);
      if (updatedCount > 0) {
        set((s) => {
          const pc = { ...s._pendingCreates };
          delete pc[ms.modelId];
          return { _pendingCreates: pc };
        });
      }
    } else {
      const ff = bumpFailure(failures, ms.modelId, now);
      set({ _failures: failures });

      get().appendLog({
        action: "error",
        modelId: ms.modelId,
        displayName: ms.displayName,
        message: `Stake failed (attempt ${ff.count}/${MAX_FAILURES}): ${createResult.error}`,
        success: false,
        error: createResult.error,
      });
    }

    break; // One action per tick
  }
}

/** 3c (renewal). Restake the earliest due session if all targets are met.
 *  Returns true if it took a terminating action. */
export async function renewalStage(
  set: PlanSet,
  get: PlanGet,
  statuses: ModelPlanStatus[],
  queue: RenewalItem[],
  walletBalance: number,
  failures: Record<string, FailureState>,
  now: number,
): Promise<boolean> {
  const state = get();
  const sorted = statuses;
  const allTargetsMet = sorted.every((ms) => ms.delta <= 0);
  const dueRenewal = allTargetsMet ? queue.find((r) => r.renewAt <= now) : null;
  if (!dueRenewal) return false;

  // Only restake if model is at target — if over target, let it expire
  const renewalStatus = statuses.find((s) => s.modelId === dueRenewal.modelId);
  const target = state.plans
    .find((p) => p.id === state.activePlanId)
    ?.targets.find((t) => t.modelId === dueRenewal.modelId);

  if (
    renewalStatus &&
    renewalStatus.actualSessions > (target?.targetSessions || 0)
  ) {
    // Over target — skip restake, let session expire naturally
    get().appendLog({
      action: "skip",
      modelId: dueRenewal.modelId,
      displayName: dueRenewal.displayName,
      message: `Skipping restake — ${renewalStatus.actualSessions} sessions, target is ${target?.targetSessions}. Letting excess expire.`,
      success: true,
    });
    set({ _actionInProgress: false });
    return true;
  }

  if (target && walletBalance >= target.morPerSession) {
    const lastCreateForModel =
      get()._lastCreatePerModel[dueRenewal.modelId] || 0;
    if (now - lastCreateForModel >= STAGGER_MS) {
      get().appendLog({
        action: "restake",
        modelId: dueRenewal.modelId,
        displayName: dueRenewal.displayName,
        message: `Restaking ${target.morPerSession} MOR (session expires in ${Math.ceil((dueRenewal.expiresAt - now) / 60_000)}m)`,
        morAmount: target.morPerSession,
        success: true,
      });

      const result = await sessionsApi
        .create(dueRenewal.modelId, target.morPerSession)
        .catch((e) => ({ ok: false as const, error: e.message }));

      if (result.ok) {
        recordCreate(set, dueRenewal.modelId);
        delete failures[dueRenewal.modelId];
        set({ _failures: failures });

        get().appendLog({
          action: "restake",
          modelId: dueRenewal.modelId,
          displayName: dueRenewal.displayName,
          message: `Restake successful`,
          morAmount: target.morPerSession,
          success: true,
        });
        await useDataStore.getState().forceRefresh();
      } else {
        const f = bumpFailure(failures, dueRenewal.modelId, now);
        set({ _failures: failures });

        get().appendLog({
          action: "error",
          modelId: dueRenewal.modelId,
          displayName: dueRenewal.displayName,
          message: `Restake failed (attempt ${f.count}/${MAX_FAILURES}): ${result.error}`,
          success: false,
          error: result.error,
        });
      }
    }
    // else: per-model stagger — skip silently
  } else if (target) {
    get().appendLog({
      action: "skip",
      modelId: dueRenewal.modelId,
      displayName: dueRenewal.displayName,
      message: `Insufficient MOR for restake (have ${walletBalance.toFixed(2)}, need ${target.morPerSession})`,
      success: false,
    });
  }

  set({ _actionInProgress: false });
  return true;
}

