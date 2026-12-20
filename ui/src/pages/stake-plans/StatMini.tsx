/** Mini stat display for the budget row */
export function StatMini({
  label,
  value,
  color,
  sub,
}: {
  label: string;
  value: string | number;
  color: string;
  sub?: string;
}) {
  return (
    <div className="bg-stone-800 border border-stone-700 px-4 py-3 text-center">
      <div className={`text-lg font-mono font-bold ${color}`}>{value}</div>
      <div className="text-[10px] text-stone-500 uppercase">{label}</div>
      {sub && <div className="text-[10px] text-amber-400 mt-0.5">{sub}</div>}
    </div>
  );
}
