/**
 * OperationProgress
 *
 * Generic shell for any background operation (reclaim, stake, close, withdraw,
 * plan-switch). Drives `useOperation(operationId)`:
 *   - top: stages + progress counter
 *   - middle: live log tail filtered by trace_id == operationId
 *             Done button enabled only when status != running
 *
 * The modal is the single source of truth for the whole flow. Closing it
 * does not cancel the backend op; the op keeps running and its final state
 * is applied to the data store when the caller's `onComplete` fires.
 *
 * Sub-pieces live in ./operationProgress (types, log formatting, StageList,
 * LogTail).
 */

import { useEffect, useMemo, useRef, useState } from "react";
import { useOperation } from "../hooks/useOperation";
import { fmtElapsed } from "./operationProgress/logFormat";
import { StageList } from "./operationProgress/StageList";
import { LogTail } from "./operationProgress/LogTail";
import type { OperationProgressProps } from "./operationProgress/types";

export type {
  OperationStage,
  OperationProgressProps,
} from "./operationProgress/types";

export function OperationProgress({
  operationId,
  title,
  subtitle,
  stages,
  onComplete,
  onFail,
  onClose,
}: OperationProgressProps) {
  const { operation, logs, error } = useOperation(operationId);

  // Elapsed timer — ticks every second while running
  const [elapsed, setElapsed] = useState(0);
  const startedAtRef = useRef<number | null>(null);
  useEffect(() => {
    if (!operation?.started_at) return;
    const t0 = new Date(operation.started_at).getTime();
    startedAtRef.current = t0;
    setElapsed(Date.now() - t0);
    if (operation.status !== "running") return;
    const iv = setInterval(() => setElapsed(Date.now() - t0), 1000);
    return () => clearInterval(iv);
  }, [operation?.started_at, operation?.status]);

  // Derive "currently closing" session from the last log entry
  const currentSession = useMemo(() => {
    for (let i = logs.length - 1; i >= 0; i--) {
      const msg = logs[i].message;
      const m = msg.match(/Closing expired session (0x[0-9a-f]+)/i);
      if (m) return m[1].slice(0, 10);
      if (msg.match(/Closed |already_closed|Reclaim: /)) break;
    }
    return null;
  }, [logs]);

  const completedRef = useRef(false);
  const failedRef = useRef(false);
  useEffect(() => {
    if (!operation) return;
    if (operation.status === "done" && !completedRef.current) {
      completedRef.current = true;
      onComplete?.((operation.result as Record<string, unknown>) || {});
    } else if (operation.status === "failed" && !failedRef.current) {
      failedRef.current = true;
      onFail?.(operation.error || "Operation failed");
    }
  }, [operation, onComplete, onFail]);

  const canClose =
    operation == null ||
    operation.status === "done" ||
    operation.status === "failed" ||
    !!error;

  const txLinks = useMemo(() => {
    if (!operation?.result) return [] as { label: string; hash: string }[];
    const r = operation.result as Record<string, unknown>;
    const closed = (r.closed as Array<Record<string, unknown>>) || [];
    return closed
      .map((c) => ({
        label: (c.sessionId as string)?.slice(0, 10) || "",
        hash: c.txHash as string,
      }))
      .filter((c) => c.hash && c.hash !== "already_closed");
  }, [operation]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm"
      onClick={(e) => {
        if (canClose && e.target === e.currentTarget) onClose();
      }}
    >
      <div className="bg-stone-900 border border-stone-600 rounded-2xl shadow-2xl w-full max-w-3xl mx-4 overflow-hidden flex flex-col max-h-[85vh]">
        {/* Header */}
        <div className="px-6 py-4 border-b border-stone-700">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-lg font-semibold text-white">{title}</h2>
              {subtitle && (
                <p className="text-xs text-stone-500 mt-0.5">{subtitle}</p>
              )}
            </div>
            <div className="flex items-center gap-3">
              {operation && (
                <span className="text-xs font-mono text-stone-400">
                  {fmtElapsed(elapsed)}
                </span>
              )}
              {operation && operation.progress.total > 0 && (
                <span className="text-xs font-mono text-stone-400">
                  {operation.progress.current}/{operation.progress.total}
                </span>
              )}
              {canClose && (
                <button
                  onClick={onClose}
                  className="text-stone-500 hover:text-white transition-colors p-1"
                >
                  <svg
                    className="w-5 h-5"
                    fill="currentColor"
                    viewBox="0 0 20 20"
                  >
                    <path
                      fillRule="evenodd"
                      d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"
                      clipRule="evenodd"
                    />
                  </svg>
                </button>
              )}
            </div>
          </div>
          {/* Progress bar */}
          {operation && operation.progress.total > 0 && (
            <div className="mt-3 h-1.5 bg-stone-800 rounded-full overflow-hidden">
              <div
                className="h-full bg-green-500 transition-all duration-500 ease-out rounded-full"
                style={{
                  width: `${Math.min(100, (operation.progress.current / operation.progress.total) * 100)}%`,
                }}
              />
            </div>
          )}
        </div>

        {/* Stages */}
        <StageList
          stages={stages}
          operation={operation}
          currentSession={currentSession}
        />

        {/* Log tail */}
        <LogTail logs={logs} />

        {/* Footer */}
        <div className="px-6 py-4 border-t border-stone-700 bg-stone-800/50 space-y-2">
          {error && (
            <div className="px-3 py-2 bg-red-500/10 border border-red-500/40 text-sm text-red-300">
              {error}
            </div>
          )}
          {operation?.status === "failed" && operation.error && (
            <div className="px-3 py-2 bg-red-500/10 border border-red-500/40 text-sm text-red-300">
              {operation.error}
            </div>
          )}
          {txLinks.length > 0 && (
            <div className="flex flex-wrap gap-1.5 text-[10px] font-mono">
              {txLinks.map((t) => (
                <a
                  key={t.hash}
                  href={`https://basescan.org/tx/${t.hash}`}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="px-1.5 py-0.5 rounded bg-blue-500/10 text-blue-300 hover:bg-blue-500/20"
                >
                  {t.label} {t.hash.slice(0, 8)}
                </a>
              ))}
            </div>
          )}
          <div className="flex justify-end">
            {canClose && (
              <button
                onClick={onClose}
                className={`px-4 py-2 text-sm font-medium transition-colors ${
                  operation?.status === "done"
                    ? "bg-green-600 hover:bg-green-500 text-white"
                    : "bg-stone-700 hover:bg-stone-600 text-white"
                }`}
              >
                {operation?.status === "done" ? "Done" : "Close"}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
