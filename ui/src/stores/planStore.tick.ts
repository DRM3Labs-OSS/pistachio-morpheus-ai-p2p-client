/**
 * PlanStore session-manager tick orchestrator. One action per tick, in
 * priority order: reclaim → withdraw → (log excess) → create → renewal →
 * all-met log. Each stage lives in planStore.tickStages. Behavior is unchanged.
 */

import { useDataStore } from "./dataStore";
import { type PlanSet, type PlanGet } from "./planStore.constants";
import {
  reclaimStage,
  withdrawStakesStage,
  logExcessStage,
  allMetStage,
} from "./planStore.tickStages";
import { createStage, renewalStage } from "./planStore.stakeStages";

export async function runTick(set: PlanSet, get: PlanGet): Promise<void> {
  const state = get();
  if (state._actionInProgress) return;

  set({ _actionInProgress: true, lastTickAt: Date.now() });

  try {
    // 1. Refresh data store to get latest sessions/wallet
    await useDataStore.getState().forceRefresh();

    // 2. Compute current status
    const statuses = get().computeStatuses();
    const queue = get().buildRenewalQueue(statuses);

    set({
      modelStatuses: statuses,
      renewalQueue: queue,
      nextTickAt: Date.now() + state.tickIntervalMs,
    });

    const now = Date.now();
    const dataState = useDataStore.getState();
    const walletBalance = parseFloat(dataState.wallet?.balance || "0");
    const failures = { ...get()._failures };

    // 3. Find ONE action to take (priority order)

    // 3a. Reclaim expired sessions first.
    if (await reclaimStage(set, get)) return;

    // 3a2. Auto-withdraw available stakes on hold.
    await withdrawStakesStage(get);

    // 3b. Log excess sessions — DO NOT close early.
    logExcessStage(get, statuses);

    // 3c. Create one below-target session (priority order).
    const sorted = [...statuses].sort((a, b) => a.priority - b.priority);
    await createStage(set, get, sorted, walletBalance, failures, now);

    // If we took a create action above, we're done for this tick.
    const tookCreateAction = sorted.some((ms) => {
      if (ms.delta <= 0 || ms.paused) return false;
      const lastCreate = get()._lastCreatePerModel[ms.modelId] || 0;
      return now - lastCreate < 5000; // Just created in this tick
    });
    if (tookCreateAction) {
      set({ _actionInProgress: false });
      return;
    }

    // 3c. Check renewal queue — ONLY if all targets are met.
    if (
      await renewalStage(set, get, sorted, queue, walletBalance, failures, now)
    ) {
      return;
    }

    // 3d. If all targets met, log once.
    allMetStage(get, sorted);
  } catch (err) {
    get().appendLog({
      action: "error",
      modelId: "manager",
      displayName: "Manager",
      message: `Tick error: ${err instanceof Error ? err.message : "unknown"}`,
      success: false,
      error: err instanceof Error ? err.message : "unknown",
    });
  }

  set({ _actionInProgress: false });
}
