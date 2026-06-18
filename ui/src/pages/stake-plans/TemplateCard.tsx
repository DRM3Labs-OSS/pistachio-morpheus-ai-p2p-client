import type { TemplateEntry, ModelHealthStatus } from "./types";

interface TemplateCardProps {
  template: TemplateEntry;
  isActive: boolean;
  isPrimary: boolean;
  switching: boolean;
  healthMap: Record<string, ModelHealthStatus>;
  onActivate: (id: string) => void;
  onEdit: (template: TemplateEntry) => void;
  onDelete?: (template: TemplateEntry) => void;
}

export function TemplateCard({
  template: t,
  isActive,
  isPrimary,
  switching,
  healthMap,
  onActivate,
  onEdit,
  onDelete,
}: TemplateCardProps) {
  return (
    <div className="relative group">
      <button
        disabled={switching || !isPrimary}
        onClick={() => {
          if (isPrimary && !isActive) onActivate(t.id);
        }}
        className={`w-full h-full text-left px-3 py-3 border-2 transition-all duration-150 ${
          isActive
            ? "bg-green-900/40 border-green-400/60 ring-2 ring-green-400/30 shadow-lg shadow-green-500/10"
            : isPrimary
              ? "bg-stone-800/50 border-stone-700/50 hover:border-cyan-400/60 hover:bg-cyan-900/30 hover:ring-2 hover:ring-cyan-400/25 hover:shadow-lg hover:shadow-cyan-500/10 hover:scale-[1.03]"
              : "bg-stone-800/50 border-stone-700/50 opacity-50 cursor-default"
        } ${switching ? "opacity-50 cursor-wait" : isPrimary ? "cursor-pointer" : "cursor-default"}`}
      >
        <div className="flex items-center gap-1.5">
          <span
            className={`text-sm font-semibold ${isActive ? "text-green-300" : "text-white"}`}
          >
            {t.name}
          </span>
          {!t.isStock && (
            <span className="text-[9px] px-1 py-0.5 bg-cyan-900/50 text-cyan-400 rounded">
              custom
            </span>
          )}
        </div>
        <div
          className={`text-[11px] mt-0.5 line-clamp-2 ${isActive ? "text-green-400/70" : "text-stone-400"}`}
        >
          {t.desc}
        </div>
        {t.targets && t.targets.length > 0 && (
          <HealthDots targets={t.targets} healthMap={healthMap} />
        )}
      </button>
      {/* Edit/Fork + Delete buttons visible on hover */}
      {isPrimary && (
        <div className="absolute top-1 right-1 flex gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity">
          <button
            onClick={(e) => {
              e.stopPropagation();
              onEdit(t);
            }}
            className="p-1 rounded bg-stone-700/80 hover:bg-stone-600 text-stone-400 hover:text-white"
            title={t.isStock ? "Fork & Edit" : "Edit"}
          >
            <svg
              className="w-3 h-3"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={2}
                d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z"
              />
            </svg>
          </button>
          {!t.isStock && onDelete && (
            <button
              onClick={(e) => {
                e.stopPropagation();
                onDelete(t);
              }}
              className="p-1 rounded bg-stone-700/80 hover:bg-red-900/80 text-stone-400 hover:text-red-400"
              title="Delete"
            >
              <svg
                className="w-3 h-3"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth={2}
                  d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"
                />
              </svg>
            </button>
          )}
        </div>
      )}
    </div>
  );
}

function HealthDots({
  targets,
  healthMap,
}: {
  targets: Array<{ modelId: string; displayName: string }>;
  healthMap: Record<string, ModelHealthStatus>;
}) {
  const normalize = (n: string) =>
    n
      .toLowerCase()
      .trim()
      .split(/[\s-]+/)
      .join("-");
  const findHealth = (name: string) => {
    const key = normalize(name);
    return healthMap[key] || healthMap[name.toLowerCase()];
  };

  const dots = targets.map((tgt) => {
    const best = findHealth(tgt.displayName) || findHealth(tgt.modelId);
    const tStale = best
      ? Date.now() - new Date(best.last_tested_at).getTime() > 3 * 86400_000
      : true;
    return { tgt, best, tStale };
  });

  return (
    <div className="flex flex-wrap items-center gap-1 mt-1.5">
      {dots.map(({ tgt, best, tStale }) => {
        const color =
          !best || tStale
            ? "bg-stone-600"
            : best.success_rate >= 0.8
              ? "bg-green-500"
              : best.success_rate >= 0.5
                ? "bg-amber-400"
                : "bg-red-500";
        const pct =
          best && !tStale ? `${Math.round(best.success_rate * 100)}%` : "";
        const label = tgt.displayName;
        const tip = !best
          ? `${label}: no data`
          : tStale
            ? `${label}: stale`
            : `${label}: ${pct}`;
        return (
          <span
            key={tgt.modelId}
            className={`inline-block w-2.5 h-2.5 rounded-sm ${color} cursor-default`}
            title={tip}
          />
        );
      })}
    </div>
  );
}
