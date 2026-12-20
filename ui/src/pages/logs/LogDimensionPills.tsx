import type { LogEntry } from "../../api/client";

// Auto-detected model/session/provider pills below the filter row. Clicking a
// pill toggles it into the search query (clearing trace mode when toggled off).
export function LogDimensionPills({
  logs,
  searchQuery,
  onToggle,
}: {
  logs: LogEntry[];
  searchQuery: string;
  onToggle: (value: string) => void;
}) {
  const models = new Set<string>();
  const sessions = new Set<string>();
  const providers = new Set<string>();
  for (const l of logs) {
    if (l.data?.model) models.add(l.data.model as string);
    if (l.data?.session) sessions.add(l.data.session as string);
    if (l.data?.provider) providers.add(l.data.provider as string);
  }
  const hasDimensions =
    models.size > 0 || sessions.size > 0 || providers.size > 0;
  if (!hasDimensions) return null;
  const pillClass = (active: boolean) =>
    `px-2 py-0.5 text-[10px] font-mono border rounded cursor-pointer transition-colors ${
      active
        ? "border-green-500 text-green-400 bg-green-500/10"
        : "border-stone-700 text-stone-500 hover:border-stone-500 hover:text-stone-300"
    }`;
  return (
    <div className="flex flex-wrap items-center gap-1.5 mt-1">
      {models.size > 0 && (
        <>
          <span className="text-[9px] uppercase tracking-wider text-stone-600 mr-1">
            Model:
          </span>
          {[...models].map((m) => (
            <button
              key={m}
              className={pillClass(searchQuery === m)}
              onClick={() => onToggle(m)}
            >
              {m}
            </button>
          ))}
        </>
      )}
      {sessions.size > 0 && (
        <>
          <span className="text-[9px] uppercase tracking-wider text-stone-600 ml-2 mr-1">
            Session:
          </span>
          {[...sessions].slice(0, 8).map((s) => (
            <button
              key={s}
              className={pillClass(searchQuery === s)}
              onClick={() => onToggle(s)}
            >
              {s}
            </button>
          ))}
        </>
      )}
      {providers.size > 0 && (
        <>
          <span className="text-[9px] uppercase tracking-wider text-stone-600 ml-2 mr-1">
            Provider:
          </span>
          {[...providers].map((p) => (
            <button
              key={p}
              className={pillClass(searchQuery === p)}
              onClick={() => onToggle(p)}
            >
              {p}
            </button>
          ))}
        </>
      )}
    </div>
  );
}
