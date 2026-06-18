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
      <PageHeader icon={<SessionsIcon />} title="Sessions">
        <button
          onClick={() => setShowNewSession(true)}
          className="inline-flex items-center gap-2 px-4 sm:px-5 py-2 sm:py-2.5 bg-green-600 hover:bg-green-500 text-white font-medium transition-colors shadow-lg shadow-green-900/30 text-sm sm:text-base"
        >
          <svg
            className="w-4 h-4 sm:w-5 sm:h-5"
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
      <p className="text-stone-400 text-sm -mt-2">
        {totalSessions > 0
          ? `${totalSessions} session${totalSessions !== 1 ? "s" : ""} across ${sessions.length} model${sessions.length !== 1 ? "s" : ""}`
          : "No active sessions"}
        <span className="ml-3 inline-flex items-center gap-3 text-stone-500">
          <span>
            <span className={`${MOR_COLORS.wallet} font-medium`}>
              {formatMor(morBuckets.wallet)}
            </span>{" "}
            available
          </span>
          <span>
            <span className={`${MOR_COLORS.staked} font-medium`}>
              {formatMor(morBuckets.staked)}
            </span>{" "}
            staked
          </span>
          <span>
            <span className={`${MOR_COLORS.reclaimable} font-medium`}>
              {formatMor(morBuckets.reclaimable)}
            </span>{" "}
            reclaimable
          </span>
          <span>
            <span className={`${MOR_COLORS.locked} font-medium`}>
              {formatMor(morBuckets.locked)}
            </span>{" "}
            locked
          </span>
        </span>
      </p>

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
