/** Log level/category styling + timestamp formatting for the TraceModal. */
import type { LogLevel, LogCategory } from "../../api/client";

// Log level colors
export const levelColors: Record<LogLevel, string> = {
  trace: "text-stone-500",
  debug: "text-cyan-400",
  info: "text-blue-400",
  warn: "text-yellow-400",
  error: "text-red-400",
};

// Category styles
export const categoryStyles: Record<
  LogCategory,
  { text: string; bg: string; border: string }
> = {
  session: { text: "text-black", bg: "bg-white", border: "border-white" },
  provider: {
    text: "text-stone-300",
    bg: "bg-stone-800",
    border: "border-stone-600",
  },
  protocol: {
    text: "text-violet-400",
    bg: "bg-transparent",
    border: "border-violet-500/50",
  },
  inference: {
    text: "text-stone-300",
    bg: "bg-stone-800",
    border: "border-stone-600",
  },
  routing: {
    text: "text-cyan-400",
    bg: "bg-transparent",
    border: "border-cyan-500/50",
  },
  pricing: {
    text: "text-yellow-400",
    bg: "bg-transparent",
    border: "border-yellow-500/50",
  },
  blockchain: {
    text: "text-orange-400",
    bg: "bg-transparent",
    border: "border-orange-500/50",
  },
  crypto: {
    text: "text-pink-400",
    bg: "bg-transparent",
    border: "border-pink-500/50",
  },
  system: {
    text: "text-stone-400",
    bg: "bg-transparent",
    border: "border-stone-500/50",
  },
  api: {
    text: "text-indigo-400",
    bg: "bg-transparent",
    border: "border-indigo-500/50",
  },
};

export function formatTimestamp(ts: number): string {
  const date = new Date(ts);
  return (
    date.toLocaleTimeString("en-US", {
      hour12: false,
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    }) +
    "." +
    String(date.getMilliseconds()).padStart(3, "0")
  );
}
