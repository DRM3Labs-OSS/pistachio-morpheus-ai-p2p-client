/**
 * StakeRowErrors — per-session errors surfaced inline inside a stake group's
 * expansion so the user can see *which* of their N sessions refused to close
 * and *why*, without reading the toast. Clustered by member session id so
 * "close failed: replacement transaction underpriced" sticks to the row that
 * actually tried to close.
 */
import type { SessionInfo } from "../../types";

export interface SessionErrorInfo {
  message: string;
  action: string;
  at: number;
}

interface StakeRowErrorsProps {
  session: SessionInfo;
  sessionErrors: Record<string, SessionErrorInfo>;
  onDismissError?: (sessionId: string) => void;
}

export function StakeRowErrors({
  session,
  sessionErrors,
  onDismissError,
}: StakeRowErrorsProps) {
  const ids = [
    ...(session.sessionIds || []),
    ...(session.sessionDetails || []).map((d) => d.sessionId),
  ];
  const errs = ids
    .map((sid) => ({ sid, info: sessionErrors[sid] }))
    .filter(
      (x): x is { sid: string; info: SessionErrorInfo } => !!x.info,
    );
  if (errs.length === 0) return null;
  return (
    <div className="space-y-2">
      {errs.map(({ sid, info }) => (
        <div
          key={sid}
          className="bg-red-900/20 border border-red-500/40 rounded p-3 text-sm overflow-hidden break-words"
        >
          <div className="flex items-start gap-2">
            <span className="text-red-400 text-lg leading-none">⚠</span>
            <div className="flex-1 min-w-0">
              <p className="text-red-300 font-medium">
                {info.action === "close"
                  ? "Close failed"
                  : `${info.action} failed`}{" "}
                on{" "}
                <span className="font-mono text-[11px] text-red-200 break-all">
                  {sid.slice(0, 18)}…
                </span>
              </p>
              <p className="mt-1 text-xs text-red-200/90 break-all whitespace-pre-wrap">
                {info.message}
              </p>
              <div className="mt-2 flex items-center gap-3">
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    navigator.clipboard.writeText(
                      JSON.stringify(
                        {
                          sessionId: sid,
                          model: session.model,
                          provider: session.providerFull,
                          providerEndpoint: session.providerEndpoint,
                          action: info.action,
                          error: info.message,
                          at: new Date(info.at).toISOString(),
                        },
                        null,
                        2,
                      ),
                    );
                  }}
                  className="px-2 py-0.5 rounded text-[10px] bg-stone-800 hover:bg-stone-700 border border-stone-700 text-stone-300 hover:text-white transition-colors"
                  title="Copy debug JSON to clipboard"
                >
                  Copy debug JSON
                </button>
                {onDismissError && (
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onDismissError(sid);
                    }}
                    className="text-[10px] text-red-300/70 hover:text-red-200"
                  >
                    dismiss
                  </button>
                )}
                <span className="text-[10px] text-red-300/50 ml-auto">
                  {new Date(info.at).toLocaleTimeString()}
                </span>
              </div>
            </div>
          </div>
        </div>
      ))}
    </div>
  );
}
