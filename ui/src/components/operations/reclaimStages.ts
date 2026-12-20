/**
 * Stage descriptors for the reclaim (close-expired) operation.
 * Mapped into OperationProgress modal's `stages` prop.
 */

import type { OperationStage } from "../OperationProgress";

export const reclaimStages: OperationStage[] = [
  {
    key: "list",
    label: "Read claimable list",
    state: (op) => {
      if (!op) return "active";
      if (op.progress.total > 0) return "done";
      if (op.status === "done") return "done";
      if (op.status === "failed") return "failed";
      return "active";
    },
    detail: (op) => {
      if (!op) return "Querying chain for expired sessions...";
      if (op.progress.total > 0)
        return `${op.progress.total} expired sessions found`;
      return undefined;
    },
  },
  {
    key: "close",
    label: "Process expired sessions",
    state: (op) => {
      if (!op) return "pending";
      if (op.progress.total === 0 && op.status === "running") return "pending";
      if (op.status === "failed") return "failed";
      if (op.progress.current >= op.progress.total && op.progress.total > 0)
        return "done";
      return "active";
    },
    detail: (op, currentSession) => {
      if (!op || op.progress.total === 0) return undefined;
      const result = op.result as Record<string, unknown> | undefined;
      const closedCount =
        typeof result?.closedCount === "number"
          ? result.closedCount
          : undefined;
      const lockedCount =
        typeof result?.lockedCount === "number"
          ? result.lockedCount
          : undefined;
      const failedCount =
        typeof result?.failedCount === "number"
          ? result.failedCount
          : undefined;
      const deadlineHit = result?.deadlineHit === true;

      const parts: string[] = [];
      if (closedCount != null || lockedCount != null || failedCount != null) {
        parts.push(`${closedCount ?? 0} closed`);
        if (lockedCount && lockedCount > 0) parts.push(`${lockedCount} locked`);
        if (failedCount && failedCount > 0) parts.push(`${failedCount} failed`);
        if (deadlineHit) parts.push("deadline reached");
      } else {
        parts.push(`${op.progress.current} of ${op.progress.total} processed`);
      }

      if (
        currentSession &&
        op.status === "running" &&
        op.progress.current < op.progress.total
      ) {
        parts.push(`closing ${currentSession}...`);
      }

      return parts.join(" · ");
    },
  },
  {
    key: "settle",
    label: "Refresh session state",
    state: (op) => {
      if (!op) return "pending";
      if (op.status === "done") return "done";
      if (op.status === "failed") return "pending";
      if (op.progress.total > 0 && op.progress.current >= op.progress.total)
        return "active";
      return "pending";
    },
    detail: (op) => {
      if (
        op &&
        op.progress.total > 0 &&
        op.progress.current >= op.progress.total &&
        op.status === "running"
      ) {
        return "Waiting for chain to confirm closes...";
      }
      return undefined;
    },
  },
];
