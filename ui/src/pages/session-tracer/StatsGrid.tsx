import type { TracerStats } from "./types";

export function StatsGrid({ stats }: { stats: TracerStats }) {
  return (
    <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-8 gap-2">
      {[
        {
          label: "SESSIONS",
          value: stats.totalSessions,
          color: "text-white",
        },
        {
          label: "STAKED",
          value: `${stats.totalStake.toFixed(0)}`,
          unit: "MOR",
          color: "text-green-400",
        },
        { label: "INITS", value: stats.initCount, color: "text-violet-400" },
        {
          label: "PROMPTS",
          value: stats.promptCount,
          color: "text-green-400",
        },
        {
          label: "ERRORS",
          value: stats.errorCount,
          color: stats.errorCount > 0 ? "text-red-400" : "text-stone-500",
        },
        {
          label: "SUCCESS",
          value: stats.successCount,
          color: "text-blue-400",
        },
        {
          label: "AVG INIT",
          value: `${stats.avgInitMs}`,
          unit: "ms",
          color: "text-cyan-400",
        },
        {
          label: "RATE",
          value: `${stats.successRate}`,
          unit: "%",
          color: stats.successRate >= 90 ? "text-green-400" : "text-amber-400",
        },
      ].map(({ label, value, unit, color }) => (
        <div
          key={label}
          className="bg-stone-800 border border-stone-700 px-3 py-2 text-center"
        >
          <div className={`text-lg font-mono font-bold ${color}`}>
            {value}
            {unit && (
              <span className="text-xs text-stone-500 ml-0.5">{unit}</span>
            )}
          </div>
          <div className="text-[9px] text-stone-500 tracking-widest mt-0.5">
            {label}
          </div>
        </div>
      ))}
    </div>
  );
}
