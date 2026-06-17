import { NEEDS, type Model, type Need } from "./models";

type ScoredModel = Model & { total: number; avg: number };

function scoreBar(val: number) {
  const color =
    val >= 8
      ? "bg-green-500"
      : val >= 5
        ? "bg-cyan-500"
        : val >= 3
          ? "bg-amber-500"
          : "bg-stone-600";
  return (
    <div className="flex items-center gap-1.5">
      <div className="w-16 h-1.5 bg-stone-800 overflow-hidden">
        <div className={`h-full ${color}`} style={{ width: `${val * 10}%` }} />
      </div>
      <span className="text-[10px] text-stone-300 tabular-nums w-3">{val}</span>
    </div>
  );
}

interface RankedTableProps {
  selected: Set<Need>;
  scored: ScoredModel[];
  maxScore: number;
}

export function RankedTable({ selected, scored, maxScore }: RankedTableProps) {
  return (
    <div>
      <h3 className="text-stone-400 text-[10px] uppercase tracking-wider font-mono mb-2">
        Best models for:{" "}
        {Array.from(selected)
          .map((s) => NEEDS.find((n) => n.key === s)?.label)
          .join(" + ")}
      </h3>
      <div className="border border-stone-700/40 overflow-x-auto">
        <table className="w-full text-sm min-w-[600px]">
          <thead>
            <tr className="border-b border-stone-700/40">
              <th className="text-left text-stone-400 text-[10px] uppercase tracking-wider font-mono p-3 w-8">
                #
              </th>
              <th className="text-left text-stone-400 text-[10px] uppercase tracking-wider font-mono p-3">
                Model
              </th>
              <th className="text-left text-stone-400 text-[10px] uppercase tracking-wider font-mono p-3">
                Params
              </th>
              <th className="text-left text-stone-400 text-[10px] uppercase tracking-wider font-mono p-3">
                Score
              </th>
              {Array.from(selected).map((s) => (
                <th
                  key={s}
                  className="text-left text-stone-400 text-[10px] uppercase tracking-wider font-mono p-3"
                >
                  {NEEDS.find((n) => n.key === s)?.label}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {scored.map((m, i) => {
              const pct = ((m.avg / maxScore) * 100).toFixed(0);
              return (
                <tr
                  key={m.name}
                  className="border-b border-stone-800/50 hover:bg-stone-800/30 group"
                >
                  <td className="p-3 text-stone-400 text-xs tabular-nums">
                    {i + 1}
                  </td>
                  <td className="p-3">
                    <div className="flex items-center gap-1.5">
                      <span className="text-white font-medium text-xs">
                        {m.name}
                      </span>
                      {m.web && (
                        <span className="text-[10px] px-1 py-0.5 bg-stone-800 text-stone-300 border border-stone-700">
                          :web
                        </span>
                      )}
                    </div>
                    <div className="text-stone-300 text-xs mt-0.5">
                      {m.notes}
                    </div>
                    <div
                      className="h-[2px] mt-1.5 bg-[#05A154]"
                      style={{ width: `${pct}%` }}
                    />
                  </td>
                  <td className="p-3 text-stone-300 text-xs font-mono">
                    {m.params}
                  </td>
                  <td className="p-3">
                    <span
                      className={`text-xs font-bold tabular-nums ${m.avg >= 8 ? "text-green-400" : m.avg >= 5 ? "text-cyan-400" : "text-stone-300"}`}
                    >
                      {m.avg.toFixed(1)}
                    </span>
                  </td>
                  {Array.from(selected).map((s) => (
                    <td key={s} className="p-3">
                      {scoreBar(m.scores[s])}
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
