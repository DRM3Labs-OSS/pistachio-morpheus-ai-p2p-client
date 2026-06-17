import { useState } from "react";
import { Link } from "react-router-dom";
import type { ManagerLogEntry } from "../../types";

const actionStyle: Record<string, { bg: string; text: string; icon: string }> =
  {
    stake: { bg: "bg-green-500/10", text: "text-green-400", icon: "▲" },
    reclaim: { bg: "bg-blue-500/10", text: "text-blue-400", icon: "↩" },
    restake: { bg: "bg-cyan-500/10", text: "text-cyan-400", icon: "⟳" },
    error: { bg: "bg-red-500/10", text: "text-red-400", icon: "✗" },
    warning: { bg: "bg-amber-500/10", text: "text-amber-400", icon: "!" },
    info: { bg: "bg-stone-500/10", text: "text-stone-400", icon: "·" },
    skip: { bg: "bg-stone-500/10", text: "text-stone-500", icon: "–" },
  };

function formatTime(ts: number): string {
  return new Date(ts).toLocaleTimeString("en-US", {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export function ManagerLog({
  entries,
  maxHeight = "400px",
}: {
  entries: ManagerLogEntry[];
  maxHeight?: string;
}) {
  const [expandedIds, setExpandedIds] = useState<Set<string>>(new Set());

  if (entries.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center py-12 text-stone-600">
        <div className="w-8 h-8 rounded-full border-2 border-stone-700 flex items-center justify-center mb-3">
          <span className="text-stone-600 text-sm">⏳</span>
        </div>
        <p className="text-sm">Waiting for plan activity...</p>
        <p className="text-xs text-stone-700 mt-1">
          The auto-staker ticks every 30 seconds
        </p>
      </div>
    );
  }

  const toggle = (id: string) =>
    setExpandedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  return (
    <div className="overflow-y-auto" style={{ maxHeight }}>
      {entries.map((entry) => {
        const s = actionStyle[entry.action] || actionStyle.info;
        const failed = entry.success === false;
        const expanded = expandedIds.has(entry.id);
        const hasDetail = failed && entry.message;
        return (
          <div key={entry.id}>
            <div
              onClick={hasDetail ? () => toggle(entry.id) : undefined}
              className={`flex items-start gap-3 px-4 py-2.5 border-b border-stone-800/40 ${s.bg} hover:bg-stone-800/20 transition-colors ${hasDetail ? "cursor-pointer" : ""}`}
            >
              <span className="text-stone-600 text-xs font-mono w-14 shrink-0 pt-0.5">
                {formatTime(entry.timestamp)}
              </span>
              <span className={`${s.text} text-sm w-4 shrink-0 pt-0.5`}>
                {s.icon}
              </span>
              <div className="flex-1 min-w-0">
                <div className="flex items-baseline gap-2">
                  <span
                    className={`text-xs font-bold uppercase tracking-wider ${s.text}`}
                  >
                    {entry.action}
                  </span>
                  <span className="text-stone-200 text-sm font-medium truncate">
                    {entry.displayName}
                  </span>
                  {entry.morAmount !== undefined && entry.morAmount > 0 && (
                    <span className="text-green-400 text-xs font-mono ml-auto shrink-0">
                      {entry.morAmount.toFixed(1)} MOR
                    </span>
                  )}
                </div>
                {entry.message && !expanded && (
                  <p
                    className={`text-xs mt-0.5 leading-relaxed truncate ${failed ? "text-red-300" : "text-stone-500"}`}
                  >
                    {entry.message}
                  </p>
                )}
              </div>
            </div>
            {expanded && (
              <div className="px-4 py-2.5 bg-stone-950/60 border-b border-stone-800/30 space-y-2">
                <p className="text-xs text-red-300 font-mono leading-relaxed break-all">
                  {entry.message}
                </p>
                <div className="flex items-center gap-3">
                  {entry.displayName && (
                    <Link
                      to={`/admin/telemetry?model=${encodeURIComponent(entry.displayName)}`}
                      className="text-[10px] text-cyan-400 hover:text-cyan-300 font-mono"
                    >
                      View in Telemetry →
                    </Link>
                  )}
                  <span className="text-[10px] text-stone-600 font-mono">
                    {new Date(entry.timestamp).toISOString()}
                  </span>
                </div>
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
