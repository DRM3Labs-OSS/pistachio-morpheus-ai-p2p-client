/** Live log tail panel for OperationProgress. */
import { useEffect, useRef, useState } from "react";
import type { LogEntry } from "../../api/client/logs";
import { fmtTs, levelColor, categoryBorder } from "./logFormat";

export function LogTail({ logs }: { logs: LogEntry[] }) {
  const logContainerRef = useRef<HTMLDivElement>(null);
  const [autoScroll, setAutoScroll] = useState(true);

  useEffect(() => {
    if (!autoScroll) return;
    const el = logContainerRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [logs, autoScroll]);

  // Detach auto-scroll when the user scrolls up.
  const onScroll = () => {
    const el = logContainerRef.current;
    if (!el) return;
    const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 20;
    setAutoScroll(atBottom);
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col">
      <div className="flex items-center justify-between px-6 py-2 border-b border-stone-800 text-[10px] uppercase tracking-wider text-stone-500">
        <span>Live log, filtered by operation</span>
        <span>
          {logs.length} entries{!autoScroll && ", paused"}
        </span>
      </div>
      <div
        ref={logContainerRef}
        onScroll={onScroll}
        className="flex-1 overflow-y-auto bg-stone-950 font-mono text-xs"
      >
        {logs.length === 0 ? (
          <div className="flex items-center justify-center h-full text-stone-600 p-6">
            Waiting for log entries...
          </div>
        ) : (
          logs.map((entry: LogEntry) => (
            <div
              key={entry.id}
              className="flex items-start gap-2 px-3 py-1 border-b border-stone-800/50 hover:bg-stone-800/30"
            >
              <span className="text-stone-500 w-20 flex-shrink-0">
                {fmtTs(entry.timestamp)}
              </span>
              <span
                className={`w-12 flex-shrink-0 uppercase text-[10px] font-bold ${levelColor[entry.level]}`}
              >
                {entry.level}
              </span>
              <span
                className={`px-1.5 py-0.5 rounded text-[10px] border flex-shrink-0 ${categoryBorder[entry.category] || "border-stone-500/50"} text-stone-400`}
              >
                {entry.category}
              </span>
              <span className="text-stone-200 flex-1 break-words">
                {entry.message}
              </span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
