/**
 * StakeRowHeader — the always-visible, clickable summary line of a stake row:
 * health dot, model name, lane count, stake, endpoint and expiry, plus the
 * expand/collapse chevron. All status flags are computed by the parent
 * StakeRow and passed in.
 */
import type { SessionInfo } from "../../types";

interface StakeRowHeaderProps {
  session: SessionInfo;
  isExpanded: boolean;
  onToggle: () => void;
  resolveModelName: (modelId: string) => string;
  expiryDisplay: string;
  allExpired: boolean;
  someExpired: boolean;
  isUnusable: boolean;
}

export function StakeRowHeader({
  session,
  isExpanded,
  onToggle,
  resolveModelName,
  expiryDisplay,
  allExpired,
  someExpired,
  isUnusable,
}: StakeRowHeaderProps) {
  return (
    <button
      type="button"
      onClick={onToggle}
      className="w-full p-4 hover:bg-stone-800/30 text-left"
    >
      <div className="flex items-center justify-between gap-4">
        <div className="flex items-center gap-3 min-w-0">
          <span
            title={
              allExpired
                ? "All sessions expired. Reclaim to recover MOR."
                : isUnusable
                  ? "Provider offline or blocked."
                  : someExpired
                    ? "Some sessions expired. Active sessions still running."
                    : session.status === "active"
                      ? "Healthy. Sessions active."
                      : session.status === "pending"
                        ? "Opening session on chain..."
                        : "Offline"
            }
            className={`w-2.5 h-2.5 rounded-full flex-shrink-0 ${
              allExpired
                ? "bg-red-500"
                : isUnusable
                  ? "bg-orange-500"
                  : someExpired
                    ? "bg-blue-400"
                    : session.status === "active"
                      ? "bg-green-500"
                      : session.status === "pending"
                        ? "bg-purple-400 animate-pulse"
                        : "bg-red-500"
            }`}
          />
          <span
            className={`font-semibold truncate ${
              allExpired
                ? "text-red-400"
                : isUnusable
                  ? "text-orange-400"
                  : "text-white"
            }`}
          >
            {resolveModelName(session.model)}
          </span>
          {session.lanes === 0 && (session.cooldownRemainingSecs ?? 0) > 0 ? (
            <span className="px-1.5 py-0.5 text-[10px] font-bold rounded bg-blue-500/20 text-blue-400 border border-blue-500/30">
              syncing
            </span>
          ) : (
            <span className="text-green-400 text-sm font-bold">
              {session.lanes}x
            </span>
          )}
          <span className="text-purple-400 text-sm font-medium hidden sm:inline">
            {parseFloat(session.stakeAmount).toFixed(2)} MOR
          </span>
          {session.providerEndpoint && (
            <span className="text-stone-500 text-xs font-mono hidden md:inline truncate max-w-[180px]">
              {session.providerEndpoint.replace(/:3333$/, "")}
            </span>
          )}
          {isUnusable && !allExpired && (
            <span className="px-1.5 py-0.5 text-[10px] font-bold rounded bg-orange-500/20 text-orange-400 border border-orange-500/30">
              no endpoint
            </span>
          )}
        </div>
        <div className="flex items-center gap-3 flex-shrink-0">
          <span
            className={`text-sm hidden sm:block ${
              allExpired
                ? "text-red-400 font-medium"
                : someExpired
                  ? "text-amber-400"
                  : "text-stone-400"
            }`}
          >
            {expiryDisplay}
          </span>
          {allExpired && (
            <span className="text-[10px] text-stone-500 hidden md:block">
              reclaimable in ~60s
            </span>
          )}
          <svg
            className={`w-4 h-4 text-stone-500 transition-transform ${isExpanded ? "rotate-180" : ""}`}
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M19 9l-7 7-7-7"
            />
          </svg>
        </div>
      </div>
    </button>
  );
}
