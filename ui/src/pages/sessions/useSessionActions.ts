/**
 * useSessionActions — close/reclaim handlers and the per-session error map
 * for the Sessions page. Extracted from useSessionsPage to keep that hook's
 * surface focused on derived state.
 */
import { useState } from "react";
import { sessionsApi } from "../../api/client";
import { operationsApi } from "../../api/client/operations";
import type { Feedback } from "./FeedbackToast";
import type { SessionInfo } from "../../types";

interface UseSessionActionsArgs {
  sessions: SessionInfo[];
  expiredSessions: Array<{ sessionId: string; stakeMor?: string }>;
  resolveModelName: (modelId: string) => string;
  setFeedback: (f: Feedback | null) => void;
  forceRefresh: () => Promise<void> | void;
  refreshWallet: () => void;
  loadExpiredSessions: () => Promise<void> | void;
  applyAuthoritativeState: (state: Record<string, unknown>) => void;
}

export function useSessionActions({
  sessions,
  expiredSessions,
  resolveModelName,
  setFeedback,
  forceRefresh,
  refreshWallet,
  loadExpiredSessions,
  applyAuthoritativeState,
}: UseSessionActionsArgs) {
  const [closingSessionId, setClosingSessionId] = useState<string | null>(null);
  const [closingExpiredId, setClosingExpiredId] = useState<string | null>(null);
  const [reclaimOperationId, setReclaimOperationId] = useState<string | null>(
    null,
  );
  const [sessionErrors, setSessionErrors] = useState<
    Record<string, { message: string; action: string; at: number }>
  >({});

  const recordSessionError = (
    sessionId: string,
    action: string,
    message: string,
  ) => {
    setSessionErrors((prev) => ({
      ...prev,
      [sessionId]: { message, action, at: Date.now() },
    }));
  };
  const clearSessionError = (sessionId: string) => {
    setSessionErrors((prev) => {
      if (!(sessionId in prev)) return prev;
      const next = { ...prev };
      delete next[sessionId];
      return next;
    });
  };

  const loadData = async () => {
    await forceRefresh();
    await loadExpiredSessions();
  };

  const handleClose = async (sessionId: string) => {
    const session = sessions.find((s) => s.id === sessionId);
    const modelName = session ? resolveModelName(session.model) : sessionId;
    setClosingSessionId(sessionId);
    setFeedback({
      type: "info",
      message: `Closing session for ${modelName}... (blockchain tx in progress)`,
    });

    try {
      const result = await sessionsApi.close(sessionId);
      if (result.ok) {
        setFeedback({
          type: "success",
          message: `Session for ${modelName} closed`,
          txHash: result.data?.txHash,
        });
        clearSessionError(sessionId);
        await loadData();
      } else {
        const isNotImplemented =
          result.error?.includes("501") ||
          result.error?.includes("not yet implemented") ||
          result.error?.includes("Not Implemented");
        if (isNotImplemented) {
          setFeedback({
            type: "info",
            message:
              "Closing sessions requires blockchain transaction. Use the CLI:",
            cliCommand: `morpheus-ai session close ${sessionId}`,
          });
        } else {
          const msg = result.error || "Failed to close session";
          setFeedback({ type: "error", message: msg });
          recordSessionError(sessionId, "close", msg);
        }
      }
    } catch (err) {
      const errorMsg =
        err instanceof Error ? err.message : "Failed to close session";
      if (errorMsg.includes("501") || errorMsg.includes("not yet implemented")) {
        setFeedback({
          type: "info",
          message:
            "Closing sessions requires blockchain transaction. Use the CLI:",
          cliCommand: `morpheus-ai session close ${sessionId}`,
        });
      } else {
        setFeedback({ type: "error", message: errorMsg });
        recordSessionError(sessionId, "close", errorMsg);
      }
    } finally {
      setClosingSessionId(null);
    }
  };

  const handleReclaimAll = async () => {
    setFeedback(null);
    const started = await operationsApi.startReclaim();
    if (!started.ok || !started.data) {
      setFeedback({
        type: "error",
        message: started.error || "Failed to start reclaim operation",
      });
      return;
    }
    setReclaimOperationId(started.data.operation_id);
  };

  const applyReclaimResult = (result: Record<string, unknown>) => {
    const closedIds = new Set(
      ((result.closed as Array<{ sessionId: string }>) || []).map((c) =>
        c.sessionId.toLowerCase(),
      ),
    );

    const remainingExpired = expiredSessions.filter(
      (s) => !closedIds.has(s.sessionId.toLowerCase()),
    );
    const remainingMor = remainingExpired.reduce(
      (sum, s) => sum + parseFloat(s.stakeMor || "0"),
      0,
    );

    applyAuthoritativeState({
      expired: {
        list: remainingExpired,
        totalReclaimableMor: remainingMor.toFixed(4),
        totalExpiredMor: remainingMor.toFixed(4),
      },
    });

    refreshWallet();
  };

  const handleCloseExpired = async (sessionId: string) => {
    setClosingExpiredId(sessionId);
    setFeedback(null);
    try {
      const result = await sessionsApi.close(sessionId);
      if (result.ok && result.data) {
        const msg = (result.data as any).alreadyClosed
          ? `Session ${sessionId.slice(0, 10)}... was already closed on-chain`
          : `Closed session ${sessionId.slice(0, 10)}...`;
        setFeedback({
          type: "success",
          message: msg,
          txHash: result.data.txHash,
        });
        await Promise.all([
          loadExpiredSessions(),
          forceRefresh(),
          refreshWallet(),
        ]);
      } else {
        setFeedback({
          type: "error",
          message: result.error || "Failed to close session",
        });
      }
    } catch (err) {
      setFeedback({
        type: "error",
        message: err instanceof Error ? err.message : "Close failed",
      });
    } finally {
      setClosingExpiredId(null);
    }
  };

  return {
    closingSessionId,
    closingExpiredId,
    reclaimOperationId,
    setReclaimOperationId,
    sessionErrors,
    clearSessionError,
    handleClose,
    handleReclaimAll,
    applyReclaimResult,
    handleCloseExpired,
  };
}
