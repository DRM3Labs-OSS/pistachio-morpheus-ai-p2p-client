export function StatCard({
  label,
  value,
  sub,
  color = "text-stone-100",
}: {
  label: string;
  value: string;
  sub?: string;
  color?: string;
}) {
  return (
    <div className="bg-stone-900/50 border border-stone-800/60 px-3 py-2">
      <div className="text-[10px] text-stone-500 uppercase tracking-wider">
        {label}
      </div>
      <div className={`text-lg font-mono font-semibold ${color}`}>{value}</div>
      {sub && <div className="text-[10px] text-stone-600">{sub}</div>}
    </div>
  );
}
