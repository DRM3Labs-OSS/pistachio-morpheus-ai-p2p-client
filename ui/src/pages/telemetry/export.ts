import { formatMs, formatTs } from "./format";
import type { TelemetryEvent, TelemetrySummary } from "./types";

export function buildTelemetryJson(
  summary: TelemetrySummary | null,
  events: TelemetryEvent[],
) {
  return JSON.stringify(
    { summary, events, exported_at: new Date().toISOString() },
    null,
    2,
  );
}

export function buildTelemetryMarkdown(
  summary: TelemetrySummary | null,
  events: TelemetryEvent[],
) {
  const s = summary;
  const lines = [
    `# Pistachio Telemetry Report`,
    ``,
    `**Exported:** ${new Date().toISOString()}`,
    s
      ? `**Events:** ${s.total_events} | **Success:** ${(s.success_rate * 100).toFixed(1)}% | **Avg Latency:** ${s.avg_latency_ms ? Math.round(s.avg_latency_ms) + "ms" : "—"} | **Tokens:** ${(s.total_prompt_tokens + s.total_completion_tokens).toLocaleString()}`
      : "",
    ``,
    `| Time | Model | Session | In | Out | Latency | Provider | Finish | Status |`,
    `|------|-------|---------|-----|-----|---------|----------|--------|--------|`,
    ...events
      .slice(0, 100)
      .map(
        (e) =>
          `| ${formatTs(e.ts)} | ${e.model || "—"} | ${e.session_id?.slice(0, 10) || "—"} | ${e.prompt_tokens ?? "—"} | ${e.completion_tokens ?? "—"} | ${formatMs(e.total_ms)} | ${formatMs(e.provider_ms)} | ${e.finish_reason || "—"} | ${e.ok ? "OK" : "FAIL"} |`,
      ),
    ``,
    `---`,
    `*Pistachio v${events[0]?.version || "unknown"}*`,
  ];
  return lines.filter(Boolean).join("\n");
}
