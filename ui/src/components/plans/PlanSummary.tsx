/** Totals summary row for the PlanEditor. */
export function PlanSummary({
  totalMor,
  totalSessions,
  modelCount,
}: {
  totalMor: number;
  totalSessions: number;
  modelCount: number;
}) {
  return (
    <div className="flex items-center gap-6 p-3 bg-stone-900/80 border border-stone-600 rounded-lg text-sm">
      <div>
        <span className="text-stone-400">Total MOR: </span>
        <span className="text-green-400 font-mono font-bold">
          {totalMor.toFixed(1)}
        </span>
      </div>
      <div>
        <span className="text-stone-400">Sessions: </span>
        <span className="text-cyan-400 font-mono font-bold">
          {totalSessions}
        </span>
      </div>
      <div>
        <span className="text-stone-400">Models: </span>
        <span className="text-white font-mono font-bold">{modelCount}</span>
      </div>
      <div>
        <span className="text-stone-400">Overlap buffer: </span>
        <span className="text-amber-400 font-mono">
          ~{(totalMor * 0.15).toFixed(1)} MOR
        </span>
      </div>
    </div>
  );
}
