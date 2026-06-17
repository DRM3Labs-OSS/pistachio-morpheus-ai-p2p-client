import type { UsageData } from "./types";
import { fmtNum, fmtTokens, timeAgo } from "./format";

const TH =
  "text-stone-400 text-[10px] uppercase tracking-wider font-mono p-3";

export function ByKeyTable({ data }: { data: UsageData }) {
  return (
    <div>
      <h3 className="text-stone-400 text-[10px] uppercase tracking-wider font-mono mb-2">
        Usage by API Key
      </h3>
      <div className="border border-stone-700/40 overflow-hidden">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-stone-700/40">
              <th className={`text-left ${TH}`}>Key</th>
              <th className={`text-right ${TH}`}>Requests</th>
              <th className={`text-right ${TH}`}>Tokens</th>
              <th className={`text-right ${TH} hidden sm:table-cell`}>
                Avg Latency
              </th>
              <th className={`text-right ${TH} hidden sm:table-cell`}>Errors</th>
              <th className={`text-right ${TH}`}>Last Active</th>
            </tr>
          </thead>
          <tbody>
            {data.by_key.length === 0 ? (
              <tr>
                <td colSpan={6} className="text-center text-stone-400 p-6">
                  No usage recorded yet
                </td>
              </tr>
            ) : (
              data.by_key.map((k) => {
                const maxReq = Math.max(
                  ...data.by_key.map((x) => x.requests),
                  1,
                );
                const pct = ((k.requests / maxReq) * 100).toFixed(0);
                return (
                  <tr
                    key={k.key_id}
                    className="border-b border-stone-800/50 hover:bg-stone-800/30"
                  >
                    <td className="p-3">
                      <div className="text-white font-medium text-xs">
                        {k.name || k.key_id.slice(0, 12) + "..."}
                      </div>
                      <div className="text-stone-400 text-[10px] font-mono">
                        {k.key_id.slice(0, 16)}...
                      </div>
                      <div
                        className="h-[2px] mt-1 bg-[#05A154]"
                        style={{ width: `${pct}%` }}
                      />
                    </td>
                    <td className="text-right p-3 text-white tabular-nums">
                      {fmtNum(k.requests)}
                    </td>
                    <td className="text-right p-3 text-[#05A154] tabular-nums">
                      {fmtTokens(k.tokens)}
                    </td>
                    <td className="text-right p-3 text-stone-400 tabular-nums hidden sm:table-cell">
                      {Math.round(k.avg_latency_ms)}ms
                    </td>
                    <td className="text-right p-3 tabular-nums hidden sm:table-cell">
                      <span
                        className={
                          k.errors > 0 ? "text-red-400" : "text-stone-400"
                        }
                      >
                        {k.errors}
                      </span>
                    </td>
                    <td className="text-right p-3 text-stone-400 text-xs">
                      {timeAgo(k.last_used)}
                    </td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}

export function BySourceTable({ data }: { data: UsageData }) {
  if ((data.by_source?.length ?? 0) === 0) return null;
  return (
    <div>
      <h3 className="text-stone-400 text-[10px] uppercase tracking-wider font-mono mb-2">
        Usage by Source
      </h3>
      <div className="border border-stone-700/40 overflow-hidden">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-stone-700/40">
              <th className={`text-left ${TH}`}>Source</th>
              <th className={`text-right ${TH}`}>Requests</th>
              <th className={`text-right ${TH}`}>Tokens</th>
              <th className={`text-right ${TH}`}>Avg Latency</th>
            </tr>
          </thead>
          <tbody>
            {data.by_source!.map((s) => {
              const label =
                s.source === "canary"
                  ? "Canary Test"
                  : s.source === "chat"
                    ? "Chat"
                    : s.source === "anthropic"
                      ? "Claude Code"
                      : s.source;
              const color =
                s.source === "canary"
                  ? "text-amber-400"
                  : s.source === "chat"
                    ? "text-[#22d3ee]"
                    : s.source === "anthropic"
                      ? "text-purple-400"
                      : "text-stone-300";
              return (
                <tr
                  key={s.source}
                  className="border-b border-stone-800/50 hover:bg-stone-800/30"
                >
                  <td className={`p-3 font-medium text-xs ${color}`}>{label}</td>
                  <td className="text-right p-3 text-white tabular-nums">
                    {fmtNum(s.requests)}
                  </td>
                  <td className="text-right p-3 text-[#05A154] tabular-nums">
                    {fmtTokens(s.tokens)}
                  </td>
                  <td className="text-right p-3 text-stone-400 tabular-nums">
                    {Math.round(s.avg_latency_ms)}ms
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}

export function ByModelTable({ data }: { data: UsageData }) {
  if (data.by_model.length === 0) return null;
  return (
    <div>
      <h3 className="text-stone-400 text-[10px] uppercase tracking-wider font-mono mb-2">
        Usage by Model
      </h3>
      <div className="border border-stone-700/40 overflow-hidden">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-stone-700/40">
              <th className={`text-left ${TH}`}>Model</th>
              <th className={`text-right ${TH}`}>Requests</th>
              <th className={`text-right ${TH}`}>Tokens</th>
            </tr>
          </thead>
          <tbody>
            {data.by_model.map((m) => {
              const maxReq = Math.max(
                ...data.by_model.map((x) => x.requests),
                1,
              );
              const pct = ((m.requests / maxReq) * 100).toFixed(0);
              return (
                <tr
                  key={m.model}
                  className="border-b border-stone-800/50 hover:bg-stone-800/30"
                >
                  <td className="p-3">
                    <div className="text-[#22d3ee] font-medium text-xs">
                      {m.model}
                    </div>
                    <div
                      className="h-[2px] mt-1 bg-[#6d28d9]"
                      style={{ width: `${pct}%` }}
                    />
                  </td>
                  <td className="text-right p-3 text-white tabular-nums">
                    {fmtNum(m.requests)}
                  </td>
                  <td className="text-right p-3 text-[#05A154] tabular-nums">
                    {fmtTokens(m.tokens)}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
