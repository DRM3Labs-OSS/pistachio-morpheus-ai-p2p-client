import type { LogLevel, LogCategory } from "../../api/client";

// Log level colors - info is BLUE
export const levelColors: Record<LogLevel, string> = {
  trace: "text-stone-500",
  debug: "text-cyan-400",
  info: "text-blue-400",
  warn: "text-amber-400",
  error: "text-red-400",
};

// Row backgrounds - full transparent (just tinted)
export const levelBgColors: Record<LogLevel, string> = {
  trace: "bg-transparent",
  debug: "bg-transparent",
  info: "bg-transparent",
  warn: "bg-transparent",
  error: "bg-transparent",
};

// Category styles - session is inverted (black on white), provider/inference are subtle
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
    text: "text-amber-400",
    bg: "bg-transparent",
    border: "border-amber-500/50",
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
