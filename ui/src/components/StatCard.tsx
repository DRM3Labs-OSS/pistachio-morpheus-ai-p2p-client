interface StatCardProps {
  label: string;
  value: string | number;
  change?: {
    value: number;
    type: "increase" | "decrease" | "neutral";
  };
  icon?: React.ReactNode;
  subtext?: string;
}

export function StatCard({
  label,
  value,
  change,
  icon,
  subtext,
}: StatCardProps) {
  return (
    <div className="bg-stone-900/90 border border-stone-700/60 rounded-lg p-4 transition-colors duration-150 hover:border-stone-600/70">
      <div className="flex items-start justify-between">
        <div>
          <p className="text-[10px] uppercase tracking-wider text-stone-500 mb-1">
            {label}
          </p>
          <p className="text-xl font-bold font-mono tabular-nums text-white">{value}</p>
          {subtext && <p className="text-xs text-stone-500 mt-1">{subtext}</p>}
          {change && (
            <div
              className={`flex items-center gap-1 mt-2 text-sm ${
                change.type === "increase"
                  ? "text-green-400"
                  : change.type === "decrease"
                    ? "text-red-400"
                    : "text-stone-400"
              }`}
            >
              {change.type === "increase" && (
                <svg
                  className="w-4 h-4"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M5 10l7-7m0 0l7 7m-7-7v18"
                  />
                </svg>
              )}
              {change.type === "decrease" && (
                <svg
                  className="w-4 h-4"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={2}
                    d="M19 14l-7 7m0 0l-7-7m7 7V3"
                  />
                </svg>
              )}
              <span>{change.value}%</span>
            </div>
          )}
        </div>
        {icon && <div className="p-2.5 rounded-md bg-stone-800/80 border border-stone-700/50">{icon}</div>}
      </div>
    </div>
  );
}
