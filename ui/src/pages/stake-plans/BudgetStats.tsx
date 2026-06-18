import { StatMini } from "./StatMini";
import { formatCountdown } from "./types";
import type { PlanSummary } from "./planHelpers";

interface BudgetStatsProps {
  summary: PlanSummary;
  morAvailable: number;
}

/** The five-stat budget overview row. */
export function BudgetStats({ summary, morAvailable }: BudgetStatsProps) {
  const { totalTarget, totalActual, totalMorCommitted, totalMorNeeded } =
    summary;
  const delta = totalTarget - totalActual;
  return (
    <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
      <StatMini
        label="Target Sessions"
        value={totalTarget}
        color="text-cyan-400"
      />
      <StatMini label="Actual Sessions" value={totalActual} color="text-white" />
      <StatMini
        label="Delta"
        value={delta > 0 ? `+${delta}` : `${delta}`}
        color={delta <= 0 ? "text-green-400" : "text-amber-400"}
      />
      <StatMini
        label="MOR Staked"
        value={`${totalMorCommitted.toFixed(1)}`}
        color="text-green-400"
      />
      <StatMini
        label="MOR Available"
        value={`${morAvailable.toFixed(1)}`}
        color={
          morAvailable >= totalMorNeeded ? "text-green-400" : "text-amber-400"
        }
        sub={
          totalMorNeeded > morAvailable
            ? `need ${(totalMorNeeded - morAvailable).toFixed(1)} more`
            : undefined
        }
      />
    </div>
  );
}

interface TickTimingProps {
  now: number;
  lastTickAt: number;
  nextTickAt: number;
}

/** Last/next tick countdown row. */
export function TickTiming({ now, lastTickAt, nextTickAt }: TickTimingProps) {
  return (
    <div className="flex items-center gap-6 text-xs text-stone-400">
      <span>
        Last tick:{" "}
        <span className="text-stone-300 font-mono">
          {formatCountdown(now - lastTickAt)} ago
        </span>
      </span>
      <span>
        Next tick:{" "}
        <span className="text-stone-300 font-mono">
          {formatCountdown(nextTickAt - now)}
        </span>
      </span>
    </div>
  );
}
