export function Table({
  headers,
  rows,
}: {
  headers: string[];
  rows: string[][];
}) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-xs font-mono">
        <thead>
          <tr className="border-b border-stone-700">
            {headers.map((h, i) => (
              <th
                key={i}
                className="text-left py-2 px-3 text-stone-400 font-semibold"
              >
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, i) => (
            <tr
              key={i}
              className="border-b border-stone-800/50 hover:bg-stone-800/30"
            >
              {row.map((cell, j) => (
                <td key={j} className="py-1.5 px-3 text-stone-300">
                  {cell}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function Warn({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex gap-2 px-3 py-2 bg-amber-900/10 border border-amber-700/30 text-amber-300 text-xs">
      <span className="text-amber-400 flex-shrink-0">&#9888;</span>
      <span>{children}</span>
    </div>
  );
}

export function Code({ children }: { children: string }) {
  return (
    <pre className="bg-stone-950 border border-stone-800 px-4 py-3 text-xs text-stone-300 font-mono overflow-x-auto whitespace-pre">
      {children}
    </pre>
  );
}
