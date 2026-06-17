/** Stage checklist for OperationProgress. */
import type { Operation } from "../../api/client/operations";
import type { OperationStage } from "./types";

export function StageList({
  stages,
  operation,
  currentSession,
}: {
  stages: OperationStage[];
  operation: Operation | null;
  currentSession: string | null;
}) {
  return (
    <div className="px-6 py-4 space-y-2 border-b border-stone-700">
      {stages.map((stage) => {
        const s = stage.state(operation);
        const icon =
          s === "done" ? (
            <div className="w-5 h-5 rounded-full bg-green-500 flex items-center justify-center flex-shrink-0">
              <svg
                className="w-3 h-3 text-white"
                fill="currentColor"
                viewBox="0 0 20 20"
              >
                <path
                  fillRule="evenodd"
                  d="M16.707 5.293a1 1 0 010 1.414l-8 8a1 1 0 01-1.414 0l-4-4a1 1 0 011.414-1.414L8 12.586l7.293-7.293a1 1 0 011.414 0z"
                  clipRule="evenodd"
                />
              </svg>
            </div>
          ) : s === "failed" ? (
            <div className="w-5 h-5 rounded-full bg-red-500 flex items-center justify-center flex-shrink-0">
              <svg
                className="w-3 h-3 text-white"
                fill="currentColor"
                viewBox="0 0 20 20"
              >
                <path
                  fillRule="evenodd"
                  d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"
                  clipRule="evenodd"
                />
              </svg>
            </div>
          ) : s === "active" ? (
            <div className="w-5 h-5 rounded-full border-2 border-green-400 border-t-transparent animate-spin flex-shrink-0" />
          ) : (
            <div className="w-5 h-5 rounded-full border-2 border-stone-700 flex-shrink-0" />
          );
        const labelColor =
          s === "done"
            ? "text-white"
            : s === "active"
              ? "text-green-300"
              : s === "failed"
                ? "text-red-300"
                : "text-stone-500";
        const detail = stage.detail?.(operation, currentSession);
        return (
          <div key={stage.key} className="flex items-start gap-3">
            {icon}
            <div className="flex-1">
              <div className={`text-sm font-medium ${labelColor}`}>
                {stage.label}
              </div>
              {detail && (
                <div className="text-xs text-stone-500 mt-0.5">{detail}</div>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}
