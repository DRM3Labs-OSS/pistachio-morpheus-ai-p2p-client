/**
 * useSessionCreation — owns the entire "open a new session" flow: the
 * CreationState machine (submitting → syncing → warming → ready/error), the
 * polling/transition/warmup effects, and the handleCreate handler. Split out
 * of useSessionsPage to keep that hook focused on page-level wiring.
 */
import { useState, useEffect } from "react";
import { sessionsApi } from "../../api/client";
import type { Feedback } from "./FeedbackToast";
import type { SessionInfo } from "../../types";
import { isNotImplementedError, normalizeApiError } from "./sessionStaking";

export type CreationState =
  | {
      step: "submitting";
      modelName: string;
      stakeMor: number;
      startedAt: number;
    }
  | {
      step: "syncing";
      modelName: string;
      stakeMor: number;
      txHash: string;
      startedAt: number;
      syncStartedAt: number;
    }
  | { step: "warming"; modelName: string; stakeMor: number; txHash: string }
  | { step: "ready"; modelName: string; stakeMor: number; txHash: string }
  | {
      step: "error";
      modelName: string;
      stakeMor: number;
      txHash?: string;
      message: string;
    };

interface UseSessionCreationArgs {
  storeSessions: SessionInfo[];
  selectedModel: string;
  stakeAmount: string;
  availableMor: number;
  resolveModelName: (modelId: string) => string;
  setFeedback: (f: Feedback | null) => void;
  forceRefresh: () => void;
  refreshWallet: () => void;
  loadExpiredSessions: () => void;
}

export function useSessionCreation({
  storeSessions,
  selectedModel,
  stakeAmount,
  availableMor,
  resolveModelName,
  setFeedback,
  forceRefresh,
  refreshWallet,
  loadExpiredSessions,
}: UseSessionCreationArgs) {
  const [creating, setCreating] = useState(false);
  const [showNewSession, setShowNewSession] = useState(false);
  const [creation, setCreation] = useState<CreationState | null>(null);
  const [nowTs, setNowTs] = useState(Date.now());

  // While syncing, refresh sessions every 3s
  useEffect(() => {
    if (creation?.step !== "syncing") return;
    const poll = () => {
      forceRefresh();
    };
    const interval = setInterval(poll, 3000);
    return () => clearInterval(interval);
  }, [creation?.step, forceRefresh]);

  // Keep the visible elapsed-seconds counter ticking while syncing
  useEffect(() => {
    if (creation?.step !== "syncing") return;
    const t = setInterval(() => setNowTs(Date.now()), 1000);
    return () => clearInterval(t);
  }, [creation?.step]);

  // Transition 'syncing' -> 'warming' when chain sees the session
  useEffect(() => {
    if (creation?.step !== "syncing") return;
    const anchorMs = creation.syncStartedAt - 5000;
    const matched = storeSessions.some((s) => {
      if (!s.sessionDetails) return false;
      return s.sessionDetails.some((d) => {
        const openedMs = d.openedAt > 1e12 ? d.openedAt : d.openedAt * 1000;
        return openedMs >= anchorMs;
      });
    });
    if (matched) {
      setCreation({
        step: "warming",
        modelName: creation.modelName,
        stakeMor: creation.stakeMor,
        txHash: creation.txHash,
      });
    }
  }, [storeSessions, creation]);

  // Warmup probe after session creation
  useEffect(() => {
    if (creation?.step !== "warming") return;
    let cancelled = false;
    const warmup = async () => {
      for (let attempt = 0; attempt < 3; attempt++) {
        if (cancelled) return;
        try {
          const res = await fetch("/inference/v1/chat/completions", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              model: creation.modelName,
              messages: [{ role: "user", content: "respond with ok" }],
              max_tokens: 5,
            }),
            signal: AbortSignal.timeout(30000),
          });
          if (res.ok) {
            const data = await res.json();
            if (data.choices?.[0]?.message?.content) {
              break;
            }
          }
        } catch {}
        if (attempt < 2) await new Promise((r) => setTimeout(r, 2000));
      }
      if (cancelled) return;
      setCreation({
        step: "ready",
        modelName: creation.modelName,
        stakeMor: creation.stakeMor,
        txHash: creation.txHash,
      });
      refreshWallet();
      loadExpiredSessions();
    };
    warmup();
    return () => {
      cancelled = true;
    };
  }, [creation, refreshWallet]);

  const handleCreate = async () => {
    if (!selectedModel) {
      setFeedback({ type: "error", message: "Please select a model" });
      return;
    }
    const stakeNum = parseFloat(stakeAmount);
    if (!stakeAmount || stakeNum < 2) {
      setFeedback({
        type: "error",
        message:
          "Minimum stake is 2 MOR. MOR is locked, not spent. Remaining MOR returns when session ends.",
      });
      return;
    }
    if (availableMor > 0 && stakeNum > availableMor) {
      setFeedback({
        type: "error",
        message: `Insufficient balance. You have ${availableMor.toFixed(2)} MOR available, tried to stake ${stakeNum} MOR.`,
      });
      return;
    }

    const modelName = resolveModelName(selectedModel);
    setFeedback(null);
    setCreating(true);
    setShowNewSession(false);
    setCreation({
      step: "submitting",
      modelName,
      stakeMor: stakeNum,
      startedAt: Date.now(),
    });

    const failCreate = (errorMsg: string) => {
      if (isNotImplementedError(errorMsg)) {
        setCreation(null);
        setFeedback({
          type: "info",
          message:
            "Session creation requires a blockchain transaction. Use the CLI:",
          cliCommand: `morpheus-ai session open ${selectedModel} --stake ${stakeAmount}`,
        });
      } else {
        setCreation({ step: "error", modelName, stakeMor: stakeNum, message: errorMsg });
      }
    };

    try {
      const result = await sessionsApi.create(selectedModel, stakeNum);
      if (result.ok && result.data) {
        const { txHash, model: actualModel } = result.data as any;
        const resolvedName = actualModel || modelName;
        setCreation({
          step: "syncing",
          modelName: resolvedName,
          stakeMor: stakeNum,
          txHash,
          startedAt: Date.now(),
          syncStartedAt: Date.now(),
        });
      } else {
        failCreate(normalizeApiError(result.error || "Failed to create session"));
      }
    } catch (err) {
      failCreate(
        err instanceof Error ? err.message : "Failed to create session",
      );
    } finally {
      setCreating(false);
    }
  };

  return {
    creating,
    showNewSession,
    setShowNewSession,
    creation,
    setCreation,
    nowTs,
    handleCreate,
  };
}
