/** A single log row inside the TraceModal timeline. */
import type { LogEntry } from "../../api/client";
import { levelColors, categoryStyles, formatTimestamp } from "./logStyles";

export function TraceLogRow({
  log,
  idx,
  baseTimestamp,
}: {
  log: LogEntry;
  idx: number;
  baseTimestamp: number;
}) {
  const style = categoryStyles[log.category] || {
    text: "text-stone-400",
    bg: "bg-transparent",
    border: "border-stone-500/50",
  };
  const relativeMs = idx === 0 ? 0 : log.timestamp - baseTimestamp;

  return (
    <div className="px-3 py-2 font-mono text-xs hover:bg-stone-900/50">
      <div className="flex items-center gap-2">
        {/* Relative time */}
        <span className="text-stone-600 w-16 text-right flex-shrink-0">
          +{relativeMs}ms
        </span>

        {/* Timestamp */}
        <span className="text-stone-500 w-24 flex-shrink-0 hidden sm:inline">
          {formatTimestamp(log.timestamp)}
        </span>

        {/* Category */}
        <span
          className={`px-1.5 py-0.5 rounded text-[10px] border ${style.text} ${style.bg} ${style.border}`}
        >
          {log.category}
        </span>

        {/* Message */}
        <span className={`flex-1 truncate ${levelColors[log.level]}`}>
          {log.message}
        </span>

        {/* Duration (if present) */}
        {log.duration_ms !== undefined && (
          <span className="text-stone-500 text-[10px]">{log.duration_ms}ms</span>
        )}
      </div>

      {/* Data (if present) */}
      {log.data && Object.keys(log.data).length > 0 && (
        <div className="mt-1 ml-16 pl-2 border-l border-stone-700">
          <pre className="text-[10px] text-stone-500 overflow-x-auto">
            {JSON.stringify(log.data, null, 2)}
          </pre>
        </div>
      )}
    </div>
  );
}
