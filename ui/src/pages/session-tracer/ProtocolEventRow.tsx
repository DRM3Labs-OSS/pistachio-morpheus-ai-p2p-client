import { formatTs, levelColor, methodColor } from "./helpers";
import type { ProtocolEvent } from "./types";

export function ProtocolEventRow({ event }: { event: ProtocolEvent }) {
  const method = event.data?.method || "";
  const mColor = methodColor[method] || "text-stone-400";
  const lColor = levelColor[event.level] || "text-stone-400";

  return (
    <div
      className={`border-b border-stone-900 px-3 py-2 hover:bg-stone-800/50 transition-colors ${
        event.level === "error" ? "bg-red-950/20" : ""
      }`}
    >
      {/* Main row */}
      <div className="flex items-center gap-2 font-mono text-xs">
        <span className="text-stone-600 w-20 flex-shrink-0">
          {formatTs(event.timestamp)}
        </span>
        <span className={`w-10 flex-shrink-0 uppercase font-bold ${lColor}`}>
          {event.level}
        </span>
        {method && (
          <span
            className={`px-1.5 py-0.5 border border-stone-700 text-[10px] ${mColor}`}
          >
            {method}
          </span>
        )}
        <span className="text-stone-200 flex-1 truncate">{event.message}</span>
        {event.data?.latency_ms !== undefined && (
          <span
            className={`text-[10px] flex-shrink-0 ${
              event.data.latency_ms > 1000
                ? "text-red-400"
                : event.data.latency_ms > 300
                  ? "text-amber-400"
                  : "text-cyan-400"
            }`}
          >
            {event.data.latency_ms}ms
          </span>
        )}
      </div>

      {/* Context row (if error or has rich data) */}
      {event.data &&
        (event.level === "error" ||
          event.data.model ||
          event.data.lanes_active !== undefined) && (
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 mt-1 pl-[88px] text-[10px]">
            {event.data.model && (
              <span className="text-stone-500">
                model:{" "}
                <span className="text-stone-300">{event.data.model}</span>
              </span>
            )}
            {event.data.provider && (
              <span className="text-stone-500">
                provider:{" "}
                <span className="text-stone-400">{event.data.provider}</span>
              </span>
            )}
            {event.data.session && (
              <span className="text-stone-500">
                session:{" "}
                <span className="text-stone-400">{event.data.session}</span>
              </span>
            )}
            {event.data.lanes_active !== undefined && (
              <span className="text-stone-500">
                lanes:{" "}
                <span className="text-stone-400">
                  {event.data.lanes_active}/{event.data.lanes_total}
                </span>
              </span>
            )}
            {event.data.stake_mor && (
              <span className="text-stone-500">
                stake:{" "}
                <span className="text-stone-400">
                  {event.data.stake_mor} MOR
                </span>
              </span>
            )}
            {event.data.attempt && (
              <span className="text-stone-500">
                attempt:{" "}
                <span className="text-amber-400">{event.data.attempt}/3</span>
              </span>
            )}
            {event.data.error && (
              <span className="text-red-400 break-all">
                {event.data.error.slice(0, 120)}
              </span>
            )}
          </div>
        )}
    </div>
  );
}
