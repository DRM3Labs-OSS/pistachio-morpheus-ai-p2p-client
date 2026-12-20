/**
 * useSessionsPage - Custom hook encapsulating all state, effects, and handlers
 * for the Sessions page. Composes useMarketProviders (marketplace fetch),
 * useSessionCreation (open flow) and useSessionActions (close/reclaim) on top
 * of derived store state.
 */

import { useState, useMemo, useEffect } from "react";
import { useDataStore } from "../../stores/dataStore";
import type { Feedback } from "./FeedbackToast";
import { buildMorBuckets } from "../../lib/morBuckets";
import { formatExpiry } from "./sessionStaking";
import { useMarketProviders } from "./useMarketProviders";
import { useSessionCreation } from "./useSessionCreation";
import { useSessionActions } from "./useSessionActions";

export type { CreationState } from "./useSessionCreation";

export function useSessionsPage() {
  const {
    sessions: storeSessions,
    models: storeModels,
    wallet,
    loading: storeLoading,
    sessionsHydrated,
    forceRefresh,
    refreshWallet,
    expiredSessions,
    expiredReclaimableMor,
    loadExpiredSessions,
    applyAuthoritativeState,
    chainAccounting,
    expiredHydrated,
  } = useDataStore();

  const [selectedProvider, setSelectedProvider] = useState("");
  const [selectedModel, setSelectedModel] = useState("");
  const [stakeAmount, setStakeAmount] = useState("100");
  const [feedback, setFeedback] = useState<Feedback | null>(null);

  const availableMor =
    wallet?.balance && wallet.balance !== "unknown"
      ? parseFloat(wallet.balance)
      : 0;

  const morBuckets = buildMorBuckets({
    wallet,
    sessions: storeSessions,
    reclaimableMor: expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    accounting: chainAccounting,
  });

  const sessions = useMemo(() => {
    return [...storeSessions].sort((a, b) => (b.lanes || 0) - (a.lanes || 0));
  }, [storeSessions]);

  const loading = storeLoading;

  const totalSessions = useMemo(() => {
    return sessions.reduce((sum, s) => sum + (s.lanes || 0), 0);
  }, [sessions]);

  const stakesByModel = useMemo(() => {
    const map: Record<string, number> = {};
    for (const s of storeSessions) {
      map[s.model] = (map[s.model] || 0) + s.lanes;
      const lower = (s.model || "").toLowerCase();
      if (lower !== s.model) map[lower] = (map[lower] || 0) + s.lanes;
    }
    return map;
  }, [storeSessions]);

  const models = useMemo(() => {
    return storeModels
      .filter(
        (m) =>
          !m.status ||
          m.status === "healthy" ||
          m.status === "degraded" ||
          m.status === "unknown",
      )
      .sort((a, b) => {
        const aStaked =
          stakesByModel[a.displayName] || stakesByModel[a.id] || 0;
        const bStaked =
          stakesByModel[b.displayName] || stakesByModel[b.id] || 0;
        if (aStaked > 0 && bStaked === 0) return -1;
        if (aStaked === 0 && bStaked > 0) return 1;
        if (aStaked !== bStaked) return bStaked - aStaked;
        return a.displayName.localeCompare(b.displayName);
      });
  }, [storeModels, stakesByModel]);

  const modelNameMap = useMemo(() => {
    const map: Record<string, string> = {};
    for (const m of storeModels) {
      map[m.id] = m.displayName;
      map[(m.id || "").toLowerCase()] = m.displayName;
    }
    return map;
  }, [storeModels]);

  const resolveModelName = (modelId: string): string => {
    return (
      modelNameMap[modelId] ||
      modelNameMap[(modelId || "").toLowerCase()] ||
      modelId
    );
  };

  const { providers, providersLoading, providerModels } = useMarketProviders(
    selectedProvider,
    setSelectedProvider,
  );

  const {
    creating,
    showNewSession,
    setShowNewSession,
    creation,
    setCreation,
    nowTs,
    handleCreate,
  } = useSessionCreation({
    storeSessions,
    selectedModel,
    stakeAmount,
    availableMor,
    resolveModelName,
    setFeedback,
    forceRefresh,
    refreshWallet,
    loadExpiredSessions,
  });

  const {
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
  } = useSessionActions({
    sessions,
    expiredSessions,
    resolveModelName,
    setFeedback,
    forceRefresh,
    refreshWallet,
    loadExpiredSessions,
    applyAuthoritativeState,
  });

  // --- Effects ---

  useEffect(() => {
    loadExpiredSessions();
  }, [loadExpiredSessions]);

  // Fetch-on-mount + focus/visibility
  useEffect(() => {
    forceRefresh();
    loadExpiredSessions();
    const onFocus = () => {
      forceRefresh();
      loadExpiredSessions();
    };
    const onVis = () => {
      if (document.visibilityState === "visible") {
        forceRefresh();
        loadExpiredSessions();
      }
    };
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVis);
    };
  }, [forceRefresh, loadExpiredSessions]);

  useEffect(() => {
    if (models.length && !selectedModel) setSelectedModel(models[0].id);
  }, [models, selectedModel]);

  useEffect(() => {
    if (feedback) {
      const timeout = feedback.type === "error" ? 30000 : 10000;
      const timer = setTimeout(() => setFeedback(null), timeout);
      return () => clearTimeout(timer);
    }
  }, [feedback]);

  return {
    // State
    sessions,
    loading,
    sessionsHydrated,
    totalSessions,
    morBuckets,
    feedback,
    setFeedback,
    showNewSession,
    setShowNewSession,
    creating,
    creation,
    setCreation,
    nowTs,
    closingSessionId,
    sessionErrors,
    clearSessionError,
    reclaimOperationId,
    setReclaimOperationId,
    closingExpiredId,
    expiredSessions,
    expiredReclaimableMor,
    // Modal props
    providers,
    providersLoading,
    selectedProvider,
    setSelectedProvider,
    selectedModel,
    setSelectedModel,
    stakeAmount,
    setStakeAmount,
    availableMor,
    providerModels,
    // Handlers
    handleCreate,
    handleClose,
    handleReclaimAll,
    handleCloseExpired,
    applyReclaimResult,
    resolveModelName,
    formatExpiry,
  };
}
