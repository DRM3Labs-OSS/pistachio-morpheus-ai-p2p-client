import { useState, useEffect } from "react";
import { Modal } from "./Modal";
import { logsApi, type LogEntry } from "../api/client";
import { TraceLogRow } from "./traceModal/TraceLogRow";

interface TraceModalProps {
  isOpen: boolean;
  onClose: () => void;
  traceId: string;
}

export function TraceModal({ isOpen, onClose, traceId }: TraceModalProps) {
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (isOpen && traceId) {
      setLoading(true);
      setError(null);
      logsApi.getByTrace(traceId).then((result) => {
        setLoading(false);
        if (result.ok && result.data) {
          // Sort by timestamp
          const sorted = [...result.data].sort(
            (a, b) => a.timestamp - b.timestamp,
          );
          setLogs(sorted);
        } else {
          setError(result.error || "Failed to load trace");
        }
      });
    }
  }, [isOpen, traceId]);

  // Calculate total duration (first to last log)
  const totalDuration =
    logs.length > 1 ? logs[logs.length - 1].timestamp - logs[0].timestamp : 0;

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      title={`Trace: ${traceId.slice(0, 12)}...`}
      size="lg"
    >
      <div className="space-y-3">
        {/* Trace summary */}
        <div className="flex items-center gap-4 text-sm text-stone-400">
          <div className="flex items-center gap-2">
            <span className="text-stone-500">Trace ID:</span>
            <code className="px-2 py-0.5 bg-stone-800 rounded text-cyan-400 text-xs">
              {traceId}
            </code>
          </div>
          {logs.length > 0 && (
            <>
              <div className="flex items-center gap-2">
                <span className="text-stone-500">Events:</span>
                <span className="text-white">{logs.length}</span>
              </div>
              <div className="flex items-center gap-2">
                <span className="text-stone-500">Duration:</span>
                <span className="text-white">{totalDuration}ms</span>
              </div>
            </>
          )}
        </div>

        {/* Loading state */}
        {loading && (
          <div className="flex items-center justify-center py-8 text-stone-400">
            <svg
              className="w-5 h-5 mr-2 animate-spin"
              viewBox="0 0 24 24"
              fill="none"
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
                d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"
              />
            </svg>
            Loading trace...
          </div>
        )}

        {/* Error state */}
        {error && <div className="py-4 text-center text-red-400">{error}</div>}

        {/* Log entries */}
        {!loading && !error && (
          <div className="max-h-96 overflow-y-auto bg-stone-950 rounded border border-stone-800">
            {logs.length === 0 ? (
              <div className="py-8 text-center text-stone-500">
                No logs found for this trace
              </div>
            ) : (
              <div className="divide-y divide-stone-800">
                {logs.map((log, idx) => (
                  <TraceLogRow
                    key={log.id || idx}
                    log={log}
                    idx={idx}
                    baseTimestamp={logs[0].timestamp}
                  />
                ))}
              </div>
            )}
          </div>
        )}

        {/* Copy trace ID button */}
        <div className="flex justify-end">
          <button
            onClick={() => {
              navigator.clipboard.writeText(traceId);
            }}
            className="px-3 py-1.5 text-sm bg-stone-800 hover:bg-stone-700 text-stone-300 rounded transition-colors"
          >
            Copy Trace ID
          </button>
        </div>
      </div>
    </Modal>
  );
}
