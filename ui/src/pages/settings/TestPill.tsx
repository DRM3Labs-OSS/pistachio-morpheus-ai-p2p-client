// ── Pass/fail health pill used in the Blacklist model rows ─────────

export function TestPill({
  total,
  passed,
  failed,
}: {
  total: number;
  passed: number;
  failed: number;
}) {
  if (total === 0)
    return <span className="text-[10px] text-stone-600">--</span>;
  const rate = passed / total;
  const maxWidth = 64;
  const capped = Math.min(total, 100);
  const width = Math.max(14, (capped / 100) * maxWidth);
  const fillPct = Math.round(rate * 100);
  const bg =
    rate >= 0.8
      ? "bg-green-500/70"
      : rate >= 0.5
        ? "bg-yellow-500/70"
        : "bg-red-500/70";
  return (
    <div className="flex items-center gap-1">
      <div
        className="h-2.5 rounded-full bg-stone-700/60 overflow-hidden flex-shrink-0"
        style={{ width }}
        title={`${passed}/${total} passed (${fillPct}%)`}
      >
        <div
          className={`h-full rounded-full ${bg}`}
          style={{ width: `${fillPct}%` }}
        />
      </div>
      <span className="text-[10px] text-stone-500 font-mono">
        {failed > 0 ? (
          <span className="text-red-400">{failed}F</span>
        ) : (
          <span className="text-green-400">{passed}P</span>
        )}
      </span>
    </div>
  );
}
