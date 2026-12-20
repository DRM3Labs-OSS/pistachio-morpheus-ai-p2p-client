/**
 * The navigation card grid on the dashboard.
 */

import { Link } from "react-router-dom";
import { compactNumber } from "../../utils/format";
import type { DashboardCard } from "./cards";

const TONE_STYLES = {
  emerald: {
    icon: "text-green-400 bg-green-500/10 border-green-500/20",
    metric: "text-green-400",
    footnote: "text-green-400/90 group-hover:text-green-300",
    hover: "hover:border-green-500/35",
  },
  amber: {
    icon: "text-amber-400 bg-amber-500/10 border-amber-500/20",
    metric: "text-amber-400",
    footnote: "text-amber-400/90 group-hover:text-amber-300",
    hover: "hover:border-amber-500/35",
  },
  neutral: {
    icon: "text-stone-300 bg-stone-800/80 border-stone-700/70",
    metric: "text-stone-100",
    footnote: "text-stone-300 group-hover:text-white",
    hover: "hover:border-stone-600/80",
  },
} as const;

export function CardGrid({ cards }: { cards: DashboardCard[] }) {
  return (
    <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 gap-3.5">
      {cards.map((card) => {
        const tone = TONE_STYLES[card.tone];
        return (
          <Link
            key={card.to}
            to={card.to}
            className={`group rounded-lg overflow-hidden border border-stone-800/90 bg-stone-900/75 hover:bg-stone-900 transition-all duration-150 ${tone.hover} hover:-translate-y-[1px] shadow-[inset_0_1px_0_rgba(255,255,255,0.03)] hover:shadow-lg hover:shadow-black/40 p-5 flex flex-col`}
          >
            {/* Top row: icon + title + metric */}
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-3 min-w-0">
                <div
                  className={`flex-shrink-0 w-9 h-9 flex items-center justify-center rounded-md border transition-transform duration-150 group-hover:scale-105 ${tone.icon}`}
                >
                  <svg
                    className="w-[18px] h-[18px]"
                    fill="none"
                    stroke="currentColor"
                    viewBox="0 0 24 24"
                  >
                    {card.icon}
                  </svg>
                </div>
                <h3 className="text-stone-100 font-semibold tracking-tight group-hover:text-white transition-colors">
                  {card.title}
                </h3>
              </div>
              {card.metric != null && (
                <div className="flex-shrink-0 text-right">
                  <div
                    className={`text-xl font-semibold font-mono tabular-nums leading-none ${tone.metric}`}
                  >
                    {compactNumber(card.metric as number)}
                  </div>
                  {card.metricLabel && (
                    <div className="text-[11px] text-stone-500 leading-tight mt-1">
                      {card.metricLabel}
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* Description — full text, no truncation */}
            <p className="text-stone-400 text-sm mt-3 leading-relaxed">
              {card.desc}
            </p>

            {/* Footnote */}
            {card.footnote && (
              <div
                className={`flex items-center justify-between text-xs font-medium mt-auto pt-3.5 border-t border-stone-800/70 ${tone.footnote}`}
              >
                <span>{card.footnote}</span>
                <span className="opacity-60 transition-transform duration-150 group-hover:translate-x-0.5 group-hover:opacity-100">
                  &rarr;
                </span>
              </div>
            )}
          </Link>
        );
      })}
    </div>
  );
}
