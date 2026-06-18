/** Formatting helpers + log styling for OperationProgress. */
import type { LogLevel, LogCategory } from "../../api/client/logs";

export function fmtElapsed(ms: number): string {
  const secs = Math.floor(ms / 1000);
  if (secs < 60) return `${secs}s`;
  const mins = Math.floor(secs / 60);
  const rem = secs % 60;
  return `${mins}m ${rem.toString().padStart(2, "0")}s`;
}

export function fmtTs(ts: number): string {
  const d = new Date(ts);
  return (
    d.toLocaleTimeString("en-US", {
      hour12: false,
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    }) +
    "." +
    String(d.getMilliseconds()).padStart(3, "0")
  );
}

export const levelColor: Record<LogLevel, string> = {
  trace: "text-stone-500",
  debug: "text-cyan-400",
  info: "text-blue-400",
  warn: "text-amber-400",
  error: "text-red-400",
};

export const categoryBorder: Record<LogCategory, string> = {
  session: "border-white/60",
  provider: "border-stone-600",
  protocol: "border-violet-500/50",
  inference: "border-stone-600",
  routing: "border-cyan-500/50",
  pricing: "border-amber-500/50",
  blockchain: "border-orange-500/50",
  crypto: "border-pink-500/50",
  system: "border-stone-500/50",
  api: "border-indigo-500/50",
};
