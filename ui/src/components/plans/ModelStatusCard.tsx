/**
 * ModelStatusCard - Shows target vs actual for a single model in the plan
 */

import type { ModelPlanStatus } from "../../types";
import { MOR_COLORS } from "../../lib/morColors";

function formatCountdown(ms: number): string {
  if (ms <= 0) return "now";
  const secs = Math.floor(ms / 1000);
  if (secs < 60) return `${secs}s`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  return `${Math.floor(secs / 3600)}h ${Math.floor((secs % 3600) / 60)}m`;
}

interface ModelStatusCardProps {
  status: ModelPlanStatus;
  onAcknowledge?: () => void;
}

export function ModelStatusCard({
  status,
  onAcknowledge,
}: ModelStatusCardProps) {
  const now = Date.now();

  // Delta indicator
  const deltaColor =
    status.delta <= 0
      ? "text-green-400"
      : status.delta === status.targetSessions
        ? "text-red-400"
        : "text-amber-400";

  const deltaIcon =
    status.delta <= 0 ? (
      <svg
        className="w-4 h-4 text-green-400"
        fill="none"
        stroke="currentColor"
        viewBox="0 0 24 24"
      >
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={2}
          d="M5 13l4 4L19 7"
        />
      </svg>
    ) : (
      <svg
        className="w-4 h-4 text-amber-400"
        fill="none"
        stroke="currentColor"
        viewBox="0 0 24 24"
      >
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={2}
          d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-2.5L13.732 4c-.77-.833-1.964-.833-2.732 0L4.082 16.5c-.77.833.192 2.5 1.732 2.5z"
        />
      </svg>
    );

  const borderColor = status.paused
    ? "border-red-500/50"
    : status.delta <= 0
      ? "border-green-500/30"
      : "border-amber-500/30";

  return (
    <div
      className={`bg-stone-800 border ${borderColor} rounded-lg p-4 space-y-3`}
    >
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2 min-w-0">
          <span className="text-xs text-stone-500 font-mono">
            #{status.priority}
          </span>
          <h4 className="text-sm font-medium text-white truncate">
            {status.displayName}
          </h4>
        </div>
        {deltaIcon}
      </div>

      {/* Target vs Actual */}
      <div className="grid grid-cols-3 gap-2 text-center">
        <div>
          <div className="text-lg font-mono font-bold text-stone-300">
            {status.targetSessions}
          </div>
          <div className="text-[10px] text-stone-500 uppercase">Target</div>
        </div>
        <div>
          <div className="text-lg font-mono font-bold text-white">
            {status.actualSessions}
          </div>
          <div className="text-[10px] text-stone-500 uppercase">Actual</div>
        </div>
        <div>
          <div className={`text-lg font-mono font-bold ${deltaColor}`}>
            {status.delta > 0
              ? `+${status.delta}`
              : status.delta === 0
                ? "0"
                : status.delta}
          </div>
          <div className="text-[10px] text-stone-500 uppercase">Delta</div>
        </div>
      </div>

      {/* MOR info */}
      <div className="flex items-center justify-between text-xs">
        <span className="text-stone-400">
          Staked:{" "}
          <span className={`${MOR_COLORS.staked} font-mono`}>
            {status.morCommitted.toFixed(1)} MOR
          </span>
        </span>
        {status.morNeeded > 0 && (
          <span className="text-amber-400 font-mono">
            need {status.morNeeded.toFixed(1)} more
          </span>
        )}
      </div>

      {/* Expiry countdown */}
      {status.earliestExpiry && (
        <div className="flex items-center justify-between text-xs">
          <span className="text-stone-400">Earliest expiry:</span>
          <span
            className={`font-mono ${
              status.earliestExpiry - now < 120_000
                ? "text-red-400"
                : status.earliestExpiry - now < 300_000
                  ? "text-amber-400"
                  : "text-stone-300"
            }`}
          >
            {formatCountdown(status.earliestExpiry - now)}
          </span>
        </div>
      )}

      {/* Next action */}
      {status.nextAction && (
        <div className="flex items-center justify-between text-xs border-t border-stone-700 pt-2">
          <span className="text-stone-400">Next:</span>
          <span
            className={`font-mono ${
              status.nextAction === "error"
                ? "text-red-400"
                : status.nextAction === "stake"
                  ? "text-cyan-400"
                  : status.nextAction === "restake"
                    ? "text-amber-400"
                    : "text-stone-300"
            }`}
          >
            {status.nextAction}
            {status.nextActionAt && status.nextActionAt > now
              ? ` in ${formatCountdown(status.nextActionAt - now)}`
              : " (pending)"}
          </span>
        </div>
      )}

      {/* Failure indicator */}
      {status.failureCount > 0 && (
        <div className="flex items-center justify-between text-xs border-t border-red-500/30 pt-2">
          <span className="text-red-400">
            {status.paused ? "PAUSED" : `Failures: ${status.failureCount}/5`}
          </span>
          {status.paused && onAcknowledge && (
            <button
              onClick={onAcknowledge}
              className="text-xs text-red-400 hover:text-red-300 underline"
            >
              Resume
            </button>
          )}
        </div>
      )}
    </div>
  );
}
