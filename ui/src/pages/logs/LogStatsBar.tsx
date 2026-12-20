// Compact totals/error/warn/info counters above the log viewer.
export function LogStatsBar({
  stats,
}: {
  stats: { total: number; error: number; warn: number; info: number };
}) {
  return (
    <div className="flex flex-wrap items-center gap-2 sm:gap-4 text-sm">
      <div className="flex items-center gap-2 px-2 sm:px-3 py-1.5 border border-stone-700 rounded">
        <span className="text-stone-400 hidden sm:inline">Total:</span>
        <span className="text-white font-mono">{stats.total}</span>
      </div>
      <div className="flex items-center gap-2 px-2 sm:px-3 py-1.5 border border-red-500/50 rounded">
        <span className="text-red-400 font-mono">{stats.error}</span>
        <span className="text-red-400 hidden sm:inline">err</span>
      </div>
      <div className="flex items-center gap-2 px-2 sm:px-3 py-1.5 border border-amber-500/50 rounded">
        <span className="text-amber-400 font-mono">{stats.warn}</span>
        <span className="text-amber-400 hidden sm:inline">warn</span>
      </div>
      <div className="flex items-center gap-2 px-2 sm:px-3 py-1.5 border border-blue-500/50 rounded">
        <span className="text-blue-400 font-mono">{stats.info}</span>
        <span className="text-blue-400 hidden sm:inline">info</span>
      </div>
    </div>
  );
}
