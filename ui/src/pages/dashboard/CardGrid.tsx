/**
 * The navigation card grid on the dashboard.
 */

import { Link } from "react-router-dom";
import { compactNumber } from "../../utils/format";
import type { DashboardCard } from "./cards";

export function CardGrid({ cards }: { cards: DashboardCard[] }) {
  return (
    <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 gap-4">
      {cards.map((card) => (
        <Link
          key={card.to}
          to={card.to}
          className="group border border-stone-700/40 bg-stone-900/50 hover:bg-stone-800/50 transition-all duration-200 hover:border-stone-600/50 p-5 flex flex-col"
          style={{ borderLeftColor: card.accent, borderLeftWidth: "3px" }}
        >
          {/* Top row: icon + title + metric */}
          <div className="flex items-start justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <div
                className="flex-shrink-0 w-10 h-10 flex items-center justify-center rounded"
                style={{ color: card.accent, background: `${card.accent}15` }}
              >
                <svg
                  className="w-5 h-5"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  {card.icon}
                </svg>
              </div>
              <h3 className="text-white font-semibold">{card.title}</h3>
            </div>
            {card.metric != null && (
              <div className="flex-shrink-0 text-right">
                <div
                  className="text-xl font-bold font-mono tabular-nums"
                  style={{ color: card.accent }}
                >
                  {compactNumber(card.metric as number)}
                </div>
                {card.metricLabel && (
                  <div className="text-[10px] text-stone-500 leading-tight">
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
              className="text-xs font-medium mt-3 pt-3 border-t border-stone-700/30"
              style={{ color: card.accent }}
            >
              {card.footnote}
            </div>
          )}
        </Link>
      ))}
    </div>
  );
}
