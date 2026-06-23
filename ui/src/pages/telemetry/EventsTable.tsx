import { useState } from "react";
import { Card, CardContent, CardHeader } from "../../components/Card";
import { DetailRow } from "./DetailRow";
import { formatMs, formatTs } from "./format";
import type { SortDir, SortKey, TelemetryEvent } from "./types";

export function EventsTable({
  sorted,
  total,
  sortKey,
  sortDir,
  toggleSort,
  setModelFilter,
  setSessionFilter,
}: {
  sorted: TelemetryEvent[];
  total: number;
  sortKey: SortKey;
  sortDir: SortDir;
  toggleSort: (key: SortKey) => void;
  setModelFilter: (v: string) => void;
  setSessionFilter: (v: string) => void;
}) {
  const [expandedIds, setExpandedIds] = useState<Set<number>>(new Set());

  const sortIcon = (key: SortKey) => {
    if (sortKey !== key)
      return <span className="text-stone-700 ml-0.5">↕</span>;
    return (
      <span className="text-green-400 ml-0.5">
        {sortDir === "asc" ? "↑" : "↓"}
      </span>
    );
  };

  return (
    <Card>
      <CardHeader title={`Events (${sorted.length} of ${total})`} />
      <CardContent className="overflow-x-auto">
        {sorted.length === 0 ? (
          <div className="text-center py-12 text-stone-600">
            No telemetry events yet.
          </div>
        ) : (
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-stone-700 text-left text-stone-500">
                <th
                  className="py-1.5 pr-3 cursor-pointer select-none"
                  onClick={() => toggleSort("ts")}
                >
                  Time {sortIcon("ts")}
                </th>
                <th className="py-1.5 pr-3">Event</th>
                <th className="py-1.5 pr-3">Model</th>
                <th className="py-1.5 pr-3">Session</th>
                <th
                  className="py-1.5 pr-3 text-right cursor-pointer select-none"
                  onClick={() => toggleSort("prompt_tokens")}
                >
                  In {sortIcon("prompt_tokens")}
                </th>
                <th
                  className="py-1.5 pr-3 text-right cursor-pointer select-none"
                  onClick={() => toggleSort("completion_tokens")}
                >
                  Out {sortIcon("completion_tokens")}
                </th>
                <th
                  className="py-1.5 pr-3 text-right cursor-pointer select-none"
                  onClick={() => toggleSort("total_ms")}
                >
                  Latency {sortIcon("total_ms")}
                </th>
                <th
                  className="py-1.5 pr-3 text-right cursor-pointer select-none"
                  onClick={() => toggleSort("provider_ms")}
                >
                  Provider {sortIcon("provider_ms")}
                </th>
                <th
                  className="py-1.5 pr-3 cursor-pointer select-none"
                  onClick={() => toggleSort("finish_reason")}
                >
                  Finish {sortIcon("finish_reason")}
                </th>
                <th
                  className="py-1.5 pr-3 cursor-pointer select-none"
                  onClick={() => toggleSort("ok")}
                >
                  Status {sortIcon("ok")}
                </th>
                <th className="py-1.5">Ver</th>
              </tr>
            </thead>
            <tbody>
              {sorted.map((e) => (
                <>
                  <tr
                    key={e.id}
                    onClick={() =>
                      setExpandedIds((prev) => {
                        const next = new Set(prev);
                        if (next.has(e.id!)) next.delete(e.id!);
                        else next.add(e.id!);
                        return next;
                      })
                    }
                    className={`border-b border-stone-800/30 cursor-pointer ${expandedIds.has(e.id!) ? "bg-stone-800/40" : e.ok ? "hover:bg-stone-800/20" : "bg-red-950/10 hover:bg-red-950/20"}`}
                  >
                    <td className="py-1.5 pr-3 font-mono text-stone-400 whitespace-nowrap">
                      {formatTs(e.ts)}
                    </td>
                    <td className="py-1.5 pr-3">
                      <span
                        className={`px-1.5 py-0.5 text-[10px] font-mono ${
                          e.event === "inference"
                            ? "bg-green-900/30 text-green-400 border border-green-800/30"
                            : e.event === "session.open"
                              ? "bg-cyan-900/30 text-cyan-400 border border-cyan-800/30"
                              : "bg-amber-900/30 text-amber-400 border border-amber-800/30"
                        }`}
                      >
                        {e.event}
                      </span>
                    </td>
                    <td className="py-1.5 pr-3 text-stone-300 max-w-[10rem] truncate">
                      <button
                        className="hover:text-green-400 transition-colors text-left"
                        onClick={(ev) => {
                          ev.stopPropagation();
                          setModelFilter(e.model || "all");
                        }}
                      >
                        {e.model || "-"}
                      </button>
                    </td>
                    <td className="py-1.5 pr-3 font-mono text-stone-500">
                      <button
                        className="hover:text-cyan-400 transition-colors"
                        title={e.session_id}
                        onClick={(ev) => {
                          ev.stopPropagation();
                          setSessionFilter(e.session_id || "");
                        }}
                      >
                        {e.session_id?.slice(0, 12) || "-"}
                      </button>
                    </td>
                    <td className="py-1.5 pr-3 text-right font-mono text-orange-400">
                      {e.prompt_tokens ?? "-"}
                    </td>
                    <td className="py-1.5 pr-3 text-right font-mono text-green-400">
                      {e.completion_tokens ?? "-"}
                    </td>
                    <td className="py-1.5 pr-3 text-right font-mono text-cyan-400">
                      {formatMs(e.total_ms)}
                    </td>
                    <td className="py-1.5 pr-3 text-right font-mono text-stone-400">
                      {formatMs(e.provider_ms)}
                    </td>
                    <td className="py-1.5 pr-3 text-stone-400">
                      {e.finish_reason || "-"}
                    </td>
                    <td className="py-1.5 pr-3">
                      {e.ok ? (
                        <span className="text-green-500">OK</span>
                      ) : (
                        <span className="text-red-400">
                          {e.error_class || "Error"}
                        </span>
                      )}
                    </td>
                    <td className="py-1.5 font-mono text-stone-600 text-[10px]">
                      {e.version || "-"}
                    </td>
                  </tr>
                  {expandedIds.has(e.id!) && (
                    <DetailRow
                      key={`detail-${e.id}`}
                      e={e}
                      onFilterSession={setSessionFilter}
                    />
                  )}
                </>
              ))}
            </tbody>
          </table>
        )}
      </CardContent>
    </Card>
  );
}
