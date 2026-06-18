/**
 * PlanStore tick stages. Each stage is one prioritized action the session
 * manager may take in a tick. Stages that take a terminating action return
 * `true` (the tick stops); otherwise `false` and the tick proceeds.
 *
 * Extracted from planStore.tick to keep that file focused on orchestration.
 * Behavior is unchanged.
 */

import { sessionsApi, walletApi } from "../api/client";
import { useDataStore } from "./dataStore";
import type { ModelPlanStatus } from "../types";
import {
  BACKOFF_BASE_MS,
  type FailureState,
  type PlanSet,
  type PlanGet,
} from "./planStore.constants";

export function bumpFailure(
  failures: Record<string, FailureState>,
  modelId: string,
  now: number,
): FailureState {
  const f = failures[modelId] || { count: 0, lastFailedAt: 0, backoffUntil: 0 };
  f.count++;
  f.lastFailedAt = now;
  f.backoffUntil =
    now + Math.min(BACKOFF_BASE_MS * Math.pow(2, f.count - 1), 300_000);
  failures[modelId] = f;
  return f;
}

export function recordCreate(set: PlanSet, modelId: string): void {
  set((s) => ({
    _lastCreatePerModel: { ...s._lastCreatePerModel, [modelId]: Date.now() },
    _pendingCreates: {
      ...s._pendingCreates,
      [modelId]: {
        count: (s._pendingCreates[modelId]?.count || 0) + 1,
        createdAt: Date.now(),
      },
    },
  }));
}

/** 3a. Reclaim expired sessions. Returns true if it took a terminating action. */
export async function reclaimStage(
  set: PlanSet,
  get: PlanGet,
): Promise<boolean> {
  const expiredResult = await sessionsApi.getExpired().catch(() => null);
  if (!(expiredResult?.ok && expiredResult.data && expiredResult.data.count > 0)) {
    return false;
  }

  get().appendLog({
    action: "reclaim",
    modelId: "all",
    displayName: "All Models",
    message: `Reclaiming ${expiredResult.data.count} expired sessions (${expiredResult.data.totalReclaimableMor} MOR)`,
    success: true,
  });

  const closeResult = await sessionsApi.closeExpired().catch((e) => ({
    ok: false as const,
    error: e.message,
  }));

  if (closeResult.ok && closeResult.data) {
    get().appendLog({
      action: "reclaim",
      modelId: "all",
      displayName: "All Models",
      message: `Reclaimed ${closeResult.data.closedCount} sessions, recovered ${closeResult.data.totalReclaimedMor} MOR`,
      morAmount: parseFloat(closeResult.data.totalReclaimedMor),
      success: true,
    });
    await useDataStore.getState().forceRefresh();
  } else {
    get().appendLog({
      action: "error",
      modelId: "all",
      displayName: "All Models",
      message: `Reclaim failed: ${closeResult.error || "unknown error"}`,
      success: false,
      error: closeResult.error,
    });
  }

  set({ _actionInProgress: false });
  return true;
}

/** 3a2. Auto-withdraw available stakes on hold. Never terminates the tick. */
export async function withdrawStakesStage(get: PlanGet): Promise<void> {
  try {
    const stakesResult = await walletApi.getStakesOnHold();
    if (!(stakesResult.ok && stakesResult.data)) return;
    const available = parseFloat(stakesResult.data.available);
    if (available <= 0.01) return;

    get().appendLog({
      action: "reclaim",
      modelId: "wallet",
      displayName: "Stakes On Hold",
      message: `Withdrawing ${available.toFixed(4)} MOR from on-hold stakes`,
      morAmount: available,
      success: true,
    });

    const withdrawResult = await walletApi.withdrawStakes();
    if (withdrawResult.ok && withdrawResult.data) {
      get().appendLog({
        action: "reclaim",
        modelId: "wallet",
        displayName: "Stakes On Hold",
        message: `Withdrew ${withdrawResult.data.withdrawn} MOR back to wallet`,
        morAmount: parseFloat(withdrawResult.data.withdrawn),
        success: true,
      });
      await useDataStore.getState().refreshWallet();
    } else {
      get().appendLog({
        action: "error",
        modelId: "wallet",
        displayName: "Stakes On Hold",
        message: `Withdraw failed: ${withdrawResult.error}`,
        success: false,
        error: withdrawResult.error,
      });
    }
  } catch {
    // Non-critical — don't fail the tick
  }
}

/** 3b. Log excess sessions once (never close early). Never terminates. */
export function logExcessStage(get: PlanGet, statuses: ModelPlanStatus[]): void {
  const overTarget = statuses.filter((ms) => ms.delta < 0);
  for (const ms of overTarget) {
    const excess = Math.abs(ms.delta);
    const lastLog = get().log[0];
    if (
      !lastLog ||
      !lastLog.message.includes(`${ms.displayName} has ${excess} excess`)
    ) {
      get().appendLog({
        action: "skip",
        modelId: ms.modelId,
        displayName: ms.displayName,
        message: `${ms.displayName} has ${excess} excess session(s) — letting expire naturally to avoid 1-day hold`,
        success: true,
      });
    }
  }
}

/** 3d. If all targets met, log once. Never terminates. */
export function allMetStage(get: PlanGet, sorted: ModelPlanStatus[]): void {
  const allMet = sorted.every((ms) => ms.delta <= 0);
  if (allMet && sorted.length > 0) {
    const lastLog = get().log[0];
    if (!lastLog || lastLog.message !== "All targets met") {
      get().appendLog({
        action: "skip",
        modelId: "all",
        displayName: "All Models",
        message: "All targets met",
        success: true,
      });
    }
  }
}
