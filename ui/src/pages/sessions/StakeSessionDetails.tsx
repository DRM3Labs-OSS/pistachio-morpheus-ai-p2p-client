/**
 * StakeSessionDetails — the per-session breakdown shown inside an expanded
 * stake group: each blockchain session's stake, remaining time, ids, copy
 * and early-close controls. Falls back to a plain session-id list when no
 * detailed session data is available.
 */
import type { SessionInfo } from "../../types";

interface StakeSessionDetailsProps {
  session: SessionInfo;
  onClose: (sessionId: string) => void;
  closingSessionId: string | null;
  askConfirm: (
    title: string,
    message: string,
    action: () => void | Promise<void>,
  ) => void;
}

export function StakeSessionDetails({
  session,
  onClose,
  closingSessionId,
  askConfirm,
}: StakeSessionDetailsProps) {
  if (session.sessionDetails && session.sessionDetails.length > 0) {
    return (
      <div className="pt-2 border-t border-stone-700/50">
        <span className="text-stone-500 text-xs block mb-2">
          Sessions ({session.sessionDetails.length})
        </span>
        <div className="space-y-2">
          {session.sessionDetails.map((detail) => {
            const openedDate = detail.openedAt
              ? new Date(detail.openedAt * 1000)
              : null;
            const expiresDate = detail.expiresAt
              ? new Date(detail.expiresAt * 1000)
              : null;
            const totalDurationMin =
              detail.openedAt && detail.expiresAt
                ? Math.round((detail.expiresAt - detail.openedAt) / 60)
                : null;
            const remainingMs = detail.expiresAt
              ? detail.expiresAt * 1000 - Date.now()
              : 0;
            const remainingMin = Math.max(0, Math.round(remainingMs / 60000));
            const isExpired = remainingMs <= 0;
            return (
              <div
                key={detail.sessionId}
                className={`text-xs px-3 py-2 rounded space-y-1 ${
                  isExpired
                    ? "bg-red-900/20 border border-red-500/20"
                    : "bg-stone-900/50"
                }`}
              >
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <span
                      className={`w-1.5 h-1.5 rounded-full ${isExpired ? "bg-red-500" : "bg-green-500"}`}
                    />
                    <span className="text-purple-400 font-medium">
                      {detail.stakeMor} MOR
                    </span>
                  </div>
                  <span
                    className={`font-medium ${isExpired ? "text-red-400" : remainingMin < 10 ? "text-orange-400" : "text-stone-400"}`}
                  >
                    {isExpired ? "expired" : `${remainingMin}m left`}
                    {totalDurationMin ? ` / ${totalDurationMin}m total` : ""}
                  </span>
                </div>
                <div className="flex items-center justify-between text-stone-500">
                  <span>
                    {openedDate
                      ? `Started ${openedDate.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`
                      : ""}
                  </span>
                  <span>
                    {expiresDate
                      ? `${isExpired ? "Ended" : "Ends"} ${expiresDate.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`
                      : ""}
                  </span>
                </div>
                <div className="flex items-center justify-between">
                  <span className="text-stone-500 font-mono truncate">
                    {detail.sessionId.slice(0, 18)}...
                    {detail.sessionId.slice(-8)}
                  </span>
                  <div className="flex items-center gap-2 flex-shrink-0">
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        navigator.clipboard.writeText(detail.sessionId);
                      }}
                      className="text-stone-500 hover:text-white"
                      title="Copy full session ID"
                    >
                      <svg
                        className="w-3.5 h-3.5"
                        fill="none"
                        stroke="currentColor"
                        viewBox="0 0 24 24"
                      >
                        <path
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          strokeWidth={2}
                          d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z"
                        />
                      </svg>
                    </button>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        const remaining = detail.expiresAt
                          ? Math.max(
                              0,
                              Math.round(
                                (detail.expiresAt * 1000 - Date.now()) / 60000,
                              ),
                            )
                          : 0;
                        const timeStr =
                          remaining > 0
                            ? `This session expires naturally in ${remaining} minute${remaining !== 1 ? "s" : ""}. `
                            : "";
                        askConfirm(
                          "Pull Back Session Early?",
                          `${timeStr}Pulling back an active session forfeits remaining time and starts the ~24h Morpheus contract hold immediately. Recommended: let it expire naturally so Auto-Reclaim + Auto-Withdraw handle it smoothly.`,
                          () => onClose(detail.sessionId),
                        );
                      }}
                      disabled={closingSessionId === detail.sessionId}
                      className="text-stone-500 hover:text-red-400 disabled:opacity-50 disabled:cursor-not-allowed"
                      title="Close this session (MOR held ~24h)"
                    >
                      {closingSessionId === detail.sessionId ? (
                        <svg
                          className="animate-spin w-3.5 h-3.5"
                          fill="none"
                          viewBox="0 0 24 24"
                        >
                          <circle
                            className="opacity-25"
                            cx="12"
                            cy="12"
                            r="10"
                            stroke="currentColor"
                            strokeWidth="4"
                          />
                          <path
                            className="opacity-75"
                            fill="currentColor"
                            d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
                          />
                        </svg>
                      ) : (
                        <svg
                          className="w-3.5 h-3.5"
                          fill="none"
                          stroke="currentColor"
                          viewBox="0 0 24 24"
                        >
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={2}
                            d="M6 18L18 6M6 6l12 12"
                          />
                        </svg>
                      )}
                    </button>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  if (session.sessionIds && session.sessionIds.length > 0) {
    return (
      <div className="pt-2 border-t border-stone-700/50">
        <span className="text-stone-500 text-xs block mb-2">
          Session IDs ({session.sessionIds.length})
        </span>
        <div className="space-y-1">
          {session.sessionIds.map((sid) => (
            <div
              key={sid}
              className="flex items-center justify-between text-xs font-mono bg-stone-900/50 px-3 py-1.5 rounded"
            >
              <span className="text-stone-400 truncate">
                {sid.slice(0, 18)}...{sid.slice(-8)}
              </span>
              <button
                onClick={(e) => {
                  e.stopPropagation();
                  navigator.clipboard.writeText(sid);
                }}
                className="text-stone-500 hover:text-white ml-2 flex-shrink-0"
                title="Copy full session ID"
              >
                <svg
                  className="w-3.5 h-3.5"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z"
                  />
                </svg>
              </button>
            </div>
          ))}
        </div>
      </div>
    );
  }

  return null;
}
