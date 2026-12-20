/**
 * StakeRow — a single model's stake group inside ActiveStakesList. Collapsed,
 * it shows a health dot, model, lanes, stake and expiry. Expanded, it surfaces
 * per-session errors, provider warnings, a stats grid, the per-session
 * breakdown, provider info, and bulk-close controls.
 */
import type { SessionInfo } from "../../types";
import { StakeRowErrors, type SessionErrorInfo } from "./StakeRowErrors";
import { StakeSessionDetails } from "./StakeSessionDetails";
import { StakeRowHeader } from "./StakeRowHeader";
import { StakeProviderWarning } from "./StakeProviderWarning";

interface StakeRowProps {
  session: SessionInfo;
  isExpanded: boolean;
  onToggle: () => void;
  resolveModelName: (modelId: string) => string;
  formatExpiry: (expiresAt: number) => string;
  onClose: (sessionId: string) => void;
  closingSessionId: string | null;
  sessionErrors: Record<string, SessionErrorInfo>;
  onDismissError?: (sessionId: string) => void;
  askConfirm: (
    title: string,
    message: string,
    action: () => void | Promise<void>,
  ) => void;
}

export function StakeRow({
  session,
  isExpanded,
  onToggle,
  resolveModelName,
  formatExpiry,
  onClose,
  closingSessionId,
  sessionErrors,
  onDismissError,
  askConfirm,
}: StakeRowProps) {
  const now = Date.now();
  const details = session.sessionDetails || [];
  const activeDetails = details.filter((d) => d.expiresAt * 1000 > now);
  const expiredCount = details.length - activeDetails.length;
  const remainingMins = activeDetails.map((d) =>
    Math.max(0, Math.round((d.expiresAt * 1000 - now) / 60000)),
  );
  const minRemaining = remainingMins.length > 0 ? Math.min(...remainingMins) : 0;
  const maxRemaining = remainingMins.length > 0 ? Math.max(...remainingMins) : 0;

  const formatRange = () => {
    if (activeDetails.length === 0) return "all expired";
    const fmt = (m: number) =>
      m >= 60 ? `${Math.floor(m / 60)}h ${m % 60}m` : `${m}m`;
    const range =
      minRemaining === maxRemaining
        ? fmt(minRemaining)
        : `${fmt(minRemaining)}-${fmt(maxRemaining)}`;
    const suffix = expiredCount > 0 ? ` (${expiredCount} expired)` : "";
    return `${range} remaining${suffix}`;
  };
  const expiryDisplay =
    details.length > 0 ? formatRange() : formatExpiry(session.expiresAt);
  const allExpired = details.length > 0 && activeDetails.length === 0;
  const someExpired = expiredCount > 0 && activeDetails.length > 0;

  const isUnusable =
    session.providerBlocked ||
    (session as unknown as { providerStatus?: string }).providerStatus ===
      "no_endpoint" ||
    (session as unknown as { providerStatus?: string }).providerStatus ===
      "provider_offline" ||
    !session.providerEndpoint;

  return (
    <div className="transition-colors">
      <StakeRowHeader
        session={session}
        isExpanded={isExpanded}
        onToggle={onToggle}
        resolveModelName={resolveModelName}
        expiryDisplay={expiryDisplay}
        allExpired={allExpired}
        someExpired={someExpired}
        isUnusable={isUnusable}
      />

      {/* Expanded Details */}
      {isExpanded && (
        <div className="px-4 pb-4 bg-stone-800/20 border-t border-stone-700/50">
          <div className="pt-4 space-y-4">
            <StakeRowErrors
              session={session}
              sessionErrors={sessionErrors}
              onDismissError={onDismissError}
            />

            <StakeProviderWarning
              session={session}
              onClose={onClose}
              askConfirm={askConfirm}
            />

            {/* Stats Grid */}
            <div className="grid grid-cols-2 sm:grid-cols-5 gap-4 text-sm">
              <div>
                <span className="text-stone-500 block">Status</span>
                {(() => {
                  const statusText = !session.providerEndpoint
                    ? "no endpoint"
                    : session.providerBlocked
                      ? "provider offline"
                      : session.status;
                  return (
                    <span
                      className={`capitalize font-medium ${
                        isUnusable
                          ? "text-orange-400"
                          : session.status === "active"
                            ? "text-green-400"
                            : session.status === "pending"
                              ? "text-amber-400"
                              : "text-red-400"
                      }`}
                    >
                      {statusText}
                    </span>
                  );
                })()}
              </div>
              <div>
                <span className="text-stone-500 block">Staked</span>
                <span className="text-purple-400 font-medium">
                  {parseFloat(session.stakeAmount).toFixed(2)} MOR
                </span>
              </div>
              <div>
                <span className="text-stone-500 block">Sessions</span>
                <span className="text-white font-medium">{session.lanes}</span>
              </div>
              <div>
                <span className="text-stone-500 block">In Use</span>
                <span className="text-white">
                  <span className="text-green-400 font-medium">
                    {session.lanesInUse}
                  </span>
                  <span className="text-stone-500"> / {session.lanes}</span>
                </span>
              </div>
              <div>
                <span className="text-stone-500 block">Expires</span>
                <span
                  className={`${allExpired ? "text-red-400" : someExpired ? "text-amber-400" : "text-stone-300"}`}
                >
                  {expiryDisplay}
                </span>
              </div>
            </div>

            {/* Per-Session Details */}
            <StakeSessionDetails
              session={session}
              onClose={onClose}
              closingSessionId={closingSessionId}
              askConfirm={askConfirm}
            />

            {/* Provider Info */}
            {(session.provider || session.providerEndpoint) && (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 text-sm pt-2 border-t border-stone-700/50">
                {session.provider && (
                  <div>
                    <span className="text-stone-500 block">Provider</span>
                    <span className="text-stone-300 font-mono text-xs truncate max-w-[140px] sm:max-w-none block">
                      {session.provider}
                    </span>
                  </div>
                )}
                {session.providerEndpoint && (
                  <div>
                    <span className="text-stone-500 block">Endpoint</span>
                    <span
                      className={`text-xs truncate max-w-[140px] sm:max-w-none block ${session.providerBlocked ? "text-orange-400" : "text-stone-300"}`}
                    >
                      {session.providerEndpoint}
                    </span>
                  </div>
                )}
              </div>
            )}

            {/* Close All */}
            {session.sessionDetails && session.sessionDetails.length > 1 && (
              <div className="flex justify-end pt-2 border-t border-stone-700/50">
                <button
                  style={{ border: "1px solid #57534e" }}
                  className="px-3 py-1.5 text-xs font-medium bg-transparent text-stone-400 hover:bg-stone-700 hover:text-white transition-colors"
                  onClick={(e) => {
                    e.stopPropagation();
                    askConfirm(
                      "Pull Back Active Sessions Early?",
                      `Force-closing all ${session.sessionDetails?.length ?? 0} active sessions forfeits remaining compute time and immediately starts the ~24h Morpheus contract hold. Recommended: let them expire naturally so Auto-Reclaim settles cleanly and Auto-Withdraw sweeps MOR back.`,
                      async () => {
                        for (const d of session.sessionDetails || []) {
                          await onClose(d.sessionId);
                        }
                      },
                    );
                  }}
                >
                  Close All {session.sessionDetails.length} Sessions
                </button>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
