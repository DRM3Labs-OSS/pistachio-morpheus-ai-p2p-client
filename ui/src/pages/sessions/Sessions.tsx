/**
 * Sessions Page - Manage Staked Inference Sessions
 *
 * This page allows users to:
 * - View their active staking sessions
 * - Create new sessions by staking MOR tokens
 * - Close existing sessions
 *
 * Key concepts:
 * - Session: Stake MOR to get free AI compute. MOR is locked, not spent — returned when session ends.
 * - Each session = 1 concurrent request slot
 * - Bigger stake = longer session (10 MOR ≈ 23 min, 100 MOR ≈ 3.8 hrs at current rates)
 * - SDK auto-renews: when a session expires, it reclaims MOR and re-stakes automatically
 *
 * Data flow:
 * - Sessions come from SDK /sessions endpoint
 * - Models come from catalog + SDK merge (see client.ts)
 * - Model names are resolved via catalog display names
 */

import { useSessionsPage } from "./useSessionsPage";
import { SessionsLoadingSkeleton } from "./SessionsLoadingSkeleton";
import { FeedbackToast } from "./FeedbackToast";
import { NewSessionModal } from "./NewSessionModal";
import { ActiveStakesList } from "./ActiveStakesList";
import { ExpiredSessionsCard } from "./ExpiredSessionsCard";
import { CreateSessionProgress } from "./CreateSessionProgress";
import { OperationProgress } from "../../components/OperationProgress";
import { reclaimStages } from "../../components/operations/reclaimStages";
import { PageHeader } from "../../components/PageHeader";
import { SessionsIcon } from "../../components/nav/icons";
import { formatMor } from "../../lib/morBuckets";
import { MOR_COLORS } from "../../lib/morColors";

export function Sessions() {
  const {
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
    handleCreate,
    handleClose,
    handleReclaimAll,
    handleCloseExpired,
    applyReclaimResult,
    resolveModelName,
    formatExpiry,
  } = useSessionsPage();

  if ((loading || !sessionsHydrated) && sessions.length === 0) {
    return <SessionsLoadingSkeleton />;
  }

  return (
    <div className="space-y-6">
      <PageHeader icon={<SessionsIcon />} title="Staked Sessions">
        <button
          onClick={() => setShowNewSession(true)}
          className="inline-flex items-center gap-2 px-4 py-2 rounded bg-green-600 hover:bg-green-500 text-white font-medium transition-all active:scale-[0.98] shadow-sm shadow-green-950/40 text-sm"
        >
          <svg
            className="w-4 h-4"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M12 4v16m8-8H4"
            />
          </svg>
          New Session
        </button>
      </PageHeader>
      <div className="rounded-lg border border-stone-800/80 bg-stone-900/50 px-4 py-2.5 flex flex-wrap items-center justify-between gap-3 text-sm">
        <span className="text-stone-300 font-medium">
          {totalSessions > 0
            ? `${totalSessions} active lane${totalSessions !== 1 ? "s" : ""} across ${sessions.length} model${sessions.length !== 1 ? "s" : ""}`
            : "No active sessions — stake MOR to open a dedicated P2P lane"}
        </span>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-stone-400">
          <span>
            <span className={`${MOR_COLORS.wallet} font-mono font-medium`}>
              {formatMor(morBuckets.wallet)}
            </span>{" "}
            available
          </span>
          <span>
            <span className={`${MOR_COLORS.staked} font-mono font-medium`}>
              {formatMor(morBuckets.staked)}
            </span>{" "}
            staked
          </span>
          <span>
            <span className={`${MOR_COLORS.reclaimable} font-mono font-medium`}>
              {formatMor(morBuckets.reclaimable)}
            </span>{" "}
            reclaimable
          </span>
          <span>
            <span className={`${MOR_COLORS.locked} font-mono font-medium`}>
              {formatMor(morBuckets.locked)}
            </span>{" "}
            locked
          </span>
        </div>
      </div>

      {feedback && (
        <FeedbackToast
          feedback={feedback}
          onDismiss={() => setFeedback(null)}
        />
      )}

      {showNewSession && (
        <NewSessionModal
          providers={providers}
          providersLoading={providersLoading}
          selectedProvider={selectedProvider}
          setSelectedProvider={setSelectedProvider}
          selectedModel={selectedModel}
          setSelectedModel={setSelectedModel}
          stakeAmount={stakeAmount}
          setStakeAmount={setStakeAmount}
          availableMor={availableMor}
          creating={creating}
          onClose={() => setShowNewSession(false)}
          onCreate={handleCreate}
          providerModels={providerModels}
        />
      )}

      {creation && (
        <CreateSessionProgress
          step={creation.step}
          modelName={creation.modelName}
          stakeMor={creation.stakeMor}
          txHash={"txHash" in creation ? creation.txHash : undefined}
          errorMessage={
            creation.step === "error" ? creation.message : undefined
          }
          syncElapsedSec={
            creation.step === "syncing"
              ? Math.max(0, Math.floor((nowTs - creation.syncStartedAt) / 1000))
              : undefined
          }
          onClose={() => setCreation(null)}
        />
      )}

      <ActiveStakesList
        sessions={sessions}
        totalSessions={totalSessions}
        resolveModelName={resolveModelName}
        formatExpiry={formatExpiry}
        onClose={handleClose}
        closingSessionId={closingSessionId}
        sessionErrors={sessionErrors}
        onDismissError={clearSessionError}
      />

      <ExpiredSessionsCard
        expiredSessions={expiredSessions}
        expiredLoading={false}
        totalReclaimable={expiredReclaimableMor}
        reclaiming={reclaimOperationId !== null}
        closingExpiredId={closingExpiredId}
        onReclaimAll={handleReclaimAll}
        onCloseExpired={handleCloseExpired}
      />

      {reclaimOperationId && (
        <OperationProgress
          operationId={reclaimOperationId}
          title="Reclaim expired sessions"
          subtitle="Checking session state and submitting any needed closes"
          stages={reclaimStages}
          onComplete={(result) =>
            applyReclaimResult(result as Record<string, unknown>)
          }
          onClose={() => setReclaimOperationId(null)}
        />
      )}
    </div>
  );
}
