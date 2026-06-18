import { formatMs } from "./format";
import { StatCard } from "./StatCard";
import type { TelemetrySummary } from "./types";

export function SummaryStats({ s }: { s: TelemetrySummary }) {
  return (
    <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-8 gap-2">
      <StatCard
        label="Inferences"
        value={s.total_inferences.toLocaleString()}
        color="text-green-400"
      />
      <StatCard
        label="Success"
        value={`${(s.success_rate * 100).toFixed(1)}%`}
        color={
          s.total_events === 0
            ? "text-stone-400"
            : s.success_rate > 0.95
              ? "text-green-400"
              : s.success_rate > 0.8
                ? "text-amber-400"
                : "text-red-400"
        }
      />
      <StatCard
        label="Avg Latency"
        value={s.avg_latency_ms ? formatMs(Math.round(s.avg_latency_ms)) : "—"}
        color="text-cyan-400"
      />
      <StatCard
        label="Prompt"
        value={s.total_prompt_tokens.toLocaleString()}
        sub="tokens in"
        color="text-orange-400"
      />
      <StatCard
        label="Completion"
        value={s.total_completion_tokens.toLocaleString()}
        sub="tokens out"
        color="text-green-400"
      />
      <StatCard
        label="Total Tokens"
        value={(
          s.total_prompt_tokens + s.total_completion_tokens
        ).toLocaleString()}
        color="text-stone-100"
      />
      <StatCard label="Providers" value={String(s.providers_seen)} />
      <StatCard label="Models" value={String(s.models_seen)} />
    </div>
  );
}
