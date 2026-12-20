import type { ManagerLogEntry, PlanModelTarget } from "../../types";
import type { SessionInfo } from "../../types/session";
import type { BackendStatus, LiveActual } from "./types";

/** Match a live session against a plan target (normalized name/id compare). */
export function matchSession(
  s: { model: string; modelId: string },
  t: { modelId: string; displayName: string },
): boolean {
  const sNorm = (s.model || "").toLowerCase().replace(/[\s_]+/g, "-");
  const tIdNorm = (t.modelId || "").toLowerCase().replace(/[\s_]+/g, "-");
  const tNameNorm = (t.displayName || "").toLowerCase().replace(/[\s_]+/g, "-");
  return sNorm === tIdNorm || sNorm === tNameNorm || s.modelId === t.modelId;
}

/** Convert backend log entries to ManagerLogEntry format (newest first). */
export function toLogEntries(backend: BackendStatus | null): ManagerLogEntry[] {
  return (backend?.log || [])
    .map((e, i) => ({
      id: `${e.timestamp}-${i}`,
      timestamp: e.timestamp,
      action: e.action as ManagerLogEntry["action"],
      modelId: e.modelId,
      displayName: e.displayName,
      message: e.message,
      morAmount: e.morAmount ?? undefined,
      success: e.success,
      error: e.error,
    }))
    .reverse();
}

/** Match plan targets against live sessions to compute actuals/committed. */
export function computeLiveActuals(
  targets: Array<{ modelId: string; displayName: string }>,
  sessions: SessionInfo[],
): LiveActual[] {
  return (targets || []).map((t) => {
    const matching = sessions.filter((s) => matchSession(s, t));
    const actual = matching.reduce((sum, s) => sum + s.lanes, 0);
    const committed = matching.reduce((sum, s) => {
      if (s.sessionDetails)
        return (
          sum +
          s.sessionDetails.reduce(
            (d, det) => d + (parseFloat(det.stakeMor) || 0),
            0,
          )
        );
      return sum + (parseFloat(s.stakeAmount) || 0);
    }, 0);
    const provider = matching[0]?.providerFull || null;
    const providerShort = matching[0]?.provider || null;
    const durations: number[] = [];
    for (const s of matching) {
      for (const det of s.sessionDetails || []) {
        if (det.openedAt > 0 && det.expiresAt > det.openedAt) {
          const diff = det.expiresAt - det.openedAt;
          // Handle millisecond timestamps if present
          durations.push(diff > 1e9 ? diff / 1000 : diff);
        }
      }
    }
    const avgDurationSecs =
      durations.length > 0
        ? durations.reduce((a, b) => a + b, 0) / durations.length
        : null;
    return {
      modelId: t.modelId,
      actual,
      committed,
      provider,
      providerShort,
      avgDurationSecs,
    };
  });
}

export interface PlanSummary {
  totalTarget: number;
  totalActual: number;
  totalMorCommitted: number;
  totalMorNeeded: number;
}

/** Summary stats for the budget row, preferring backend modelStatuses. */
export function computeSummary(
  activePlan: BackendStatus["plan"],
  modelStatuses: BackendStatus["modelStatuses"],
  liveActuals: LiveActual[],
): PlanSummary {
  const totalTarget =
    activePlan?.targets.reduce((sum, t) => sum + t.targetSessions, 0) || 0;
  const totalActual =
    modelStatuses.length > 0
      ? modelStatuses.reduce((sum, s) => sum + s.actualSessions, 0)
      : liveActuals.reduce((sum, a) => sum + a.actual, 0);
  const totalMorCommitted =
    modelStatuses.length > 0
      ? modelStatuses.reduce((sum, s) => sum + s.morCommitted, 0)
      : liveActuals.reduce((sum, a) => sum + a.committed, 0);
  const totalMorNeeded =
    modelStatuses.length > 0
      ? modelStatuses.reduce((sum, s) => sum + s.morNeeded, 0)
      : (activePlan?.targets || []).reduce((sum, t) => {
          const live = liveActuals.find((a) => a.modelId === t.modelId);
          const delta = t.targetSessions - (live?.actual || 0);
          return sum + Math.max(0, delta) * t.morPerSession;
        }, 0);
  return { totalTarget, totalActual, totalMorCommitted, totalMorNeeded };
}

/** Map a backend plan's targets to editable PlanModelTarget[]. */
export function planTargetsToEditable(
  targets: NonNullable<BackendStatus["plan"]>["targets"],
): PlanModelTarget[] {
  return targets.map((t) => ({
    modelId: t.modelId,
    displayName: t.displayName,
    targetSessions: t.targetSessions,
    morPerSession: t.morPerSession,
    priority: t.priority,
    ...(t.provider
      ? { provider: t.provider, providerEndpoint: t.providerEndpoint }
      : {}),
  }));
}

const GROUP_ORDER = [
  "All-In",
  "Model Family",
  "Strategy",
  "Capability",
  "Use Case",
  "Custom",
  "Other",
];

/** Group templates by their `group` and return ordered group names + map. */
export function groupTemplates<T extends { group?: string }>(
  templates: T[],
): { sorted: string[]; groups: Record<string, T[]> } {
  const groups: Record<string, T[]> = {};
  for (const t of templates) {
    const g = t.group || "Other";
    (groups[g] ??= []).push(t);
  }
  const sorted = GROUP_ORDER.filter((g) => groups[g]).concat(
    Object.keys(groups).filter((g) => !GROUP_ORDER.includes(g)),
  );
  return { sorted, groups };
}
