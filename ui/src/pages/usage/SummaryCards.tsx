import type { UsageData } from "./types";
import { fmtNum, fmtTokens } from "./format";

export function SummaryCards({ data }: { data: UsageData }) {
  const errorRate =
    data.today.requests > 0
      ? ((data.today.errors / data.today.requests) * 100).toFixed(1)
      : "0.0";

  return (
    <div className="grid grid-cols-2 lg:grid-cols-4 gap-px bg-stone-700/40 border border-stone-700/40">
      <div className="bg-stone-900/50 p-4">
        <div className="text-stone-400 text-[10px] uppercase tracking-wider font-mono">
          Requests Today
        </div>
        <div className="text-white text-2xl font-bold mt-1 tabular-nums">
          {fmtNum(data.today.requests)}
        </div>
        <div className="text-stone-400 text-xs mt-0.5">
          {fmtNum(data.all_time.requests)} all time
        </div>
      </div>
      <div className="bg-stone-900/50 p-4">
        <div className="text-stone-400 text-[10px] uppercase tracking-wider font-mono">
          Tokens Today
        </div>
        <div className="text-[#05A154] text-2xl font-bold mt-1 tabular-nums">
          {fmtTokens(data.today.tokens)}
        </div>
        <div className="text-stone-400 text-xs mt-0.5">
          {fmtTokens(data.all_time.tokens)} all time
        </div>
      </div>
      <div className="bg-stone-900/50 p-4">
        <div className="text-stone-400 text-[10px] uppercase tracking-wider font-mono">
          Error Rate
        </div>
        <div
          className={`text-2xl font-bold mt-1 tabular-nums ${parseFloat(errorRate) > 5 ? "text-red-400" : parseFloat(errorRate) > 0 ? "text-amber-400" : "text-stone-400"}`}
        >
          {errorRate}%
        </div>
        <div className="text-stone-400 text-xs mt-0.5">
          {fmtNum(data.today.errors)} errors today
        </div>
      </div>
      <div className="bg-stone-900/50 p-4">
        <div className="text-stone-400 text-[10px] uppercase tracking-wider font-mono">
          Active Keys
        </div>
        <div className="text-[#1d4ed8] text-2xl font-bold mt-1 tabular-nums">
          {data.by_key.length}
        </div>
        <div className="text-stone-400 text-xs mt-0.5">
          with logged requests
        </div>
      </div>
    </div>
  );
}
