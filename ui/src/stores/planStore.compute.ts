/**
 * PlanStore status + renewal-queue computation. Pure-ish derivations over the
 * current plan and the data store's session list. Extracted from planStore.ts.
 */

import { useDataStore } from "./dataStore";
import type {
  ManagerActionType,
  ModelPlanStatus,
  RenewalItem,
} from "../types";
import {
  RENEWAL_LEAD_FRACTION,
  MIN_RENEWAL_LEAD_MS,
  MAX_FAILURES,
  sessionMatchesTarget,
  type PlanGet,
} from "./planStore.constants";

export function computeStatuses(get: PlanGet): ModelPlanStatus[] {
  const state = get();
  const plan = state.plans.find((p) => p.id === state.activePlanId);
  if (!plan) return [];

  const dataState = useDataStore.getState();
  const sessions = dataState.sessions;
  const now = Date.now();

  // Clean up stale pending creates (older than 2 minutes = cache should have synced)
  const pendingCreates = { ...state._pendingCreates };
  for (const [k, v] of Object.entries(pendingCreates)) {
    if (now - v.createdAt > 120_000) delete pendingCreates[k];
  }

  return plan.targets.map((target) => {
    const modelSessions = sessions.filter((s) =>
      sessionMatchesTarget(s, target),
    );

    // Count actual sessions — use pending as a FLOOR (not additive)
    // Pending represents sessions we created but cache hasn't confirmed yet.
    // Once cache catches up, fromCache >= pending and pending has no effect.
    const fromCache = modelSessions.reduce((sum, s) => sum + s.lanes, 0);
    const pending = pendingCreates[target.modelId]?.count || 0;
    const actualSessions = Math.max(fromCache, pending);

    let morCommitted = 0;
    for (const s of modelSessions) {
      if (s.sessionDetails) {
        for (const d of s.sessionDetails) {
          morCommitted += parseFloat(d.stakeMor) || 0;
        }
      } else {
        morCommitted += parseFloat(s.stakeAmount) || 0;
      }
    }

    const delta = target.targetSessions - actualSessions;
    const morNeeded = Math.max(0, delta) * target.morPerSession;

    let earliestExpiry: number | null = null;
    let latestExpiry: number | null = null;
    for (const s of modelSessions) {
      const exp = s.expiresAt;
      if (exp > 0) {
        if (!earliestExpiry || exp < earliestExpiry) earliestExpiry = exp;
        if (!latestExpiry || exp > latestExpiry) latestExpiry = exp;
      }
    }

    let nextAction: ManagerActionType | null = null;
    let nextActionAt: number | null = null;

    const failure = state._failures[target.modelId];
    const paused = (failure?.count || 0) >= MAX_FAILURES;

    if (paused) {
      nextAction = "error";
    } else if (delta > 0) {
      nextAction = "stake";
      nextActionAt = now;
    } else if (earliestExpiry) {
      // earliestExpiry comes from SessionInfo.expiresAt which is already in ms
      const createdMs = modelSessions[0]?.createdAt || now;
      const sessionDuration = earliestExpiry - createdMs;
      const leadTime = Math.max(
        sessionDuration * RENEWAL_LEAD_FRACTION,
        MIN_RENEWAL_LEAD_MS,
      );
      const renewAt = earliestExpiry - leadTime;
      nextAction = "restake";
      nextActionAt = renewAt <= now ? now : renewAt;
    }

    return {
      modelId: target.modelId,
      displayName: target.displayName,
      priority: target.priority,
      targetSessions: target.targetSessions,
      actualSessions,
      delta,
      morCommitted,
      morPerSession: target.morPerSession,
      morNeeded,
      earliestExpiry,
      latestExpiry,
      nextAction,
      nextActionAt,
      failureCount: failure?.count || 0,
      paused,
    };
  });
}

export function buildRenewalQueue(statuses: ModelPlanStatus[]): RenewalItem[] {
  const now = Date.now();
  const dataState = useDataStore.getState();
  const queue: RenewalItem[] = [];

  for (const ms of statuses) {
    if (ms.paused || !ms.earliestExpiry) continue;
    // Don't queue renewals for models over target — let excess expire
    if (ms.actualSessions > ms.targetSessions) continue;

    const modelSessions = dataState.sessions.filter((s) =>
      sessionMatchesTarget(s, ms),
    );

    for (const s of modelSessions) {
      if (!s.sessionDetails) continue;
      for (const detail of s.sessionDetails) {
        // sessionDetails timestamps are unix seconds, convert to ms
        const expiresAt =
          detail.expiresAt > 1e12 ? detail.expiresAt : detail.expiresAt * 1000;
        const openedAt =
          detail.openedAt > 1e12 ? detail.openedAt : detail.openedAt * 1000;
        if (expiresAt <= 0) continue;

        const sessionDuration = expiresAt - openedAt;
        const leadTime = Math.max(
          sessionDuration * RENEWAL_LEAD_FRACTION,
          MIN_RENEWAL_LEAD_MS,
        );
        const renewAt = expiresAt - leadTime;

        if (renewAt <= now + leadTime * 2) {
          queue.push({
            modelId: ms.modelId,
            displayName: ms.displayName,
            sessionId: detail.sessionId,
            expiresAt,
            morStaked: parseFloat(detail.stakeMor) || 0,
            priority: ms.priority,
            renewAt,
          });
        }
      }
    }
  }

  queue.sort((a, b) => {
    if (a.priority !== b.priority) return a.priority - b.priority;
    return a.renewAt - b.renewAt;
  });

  return queue;
}
