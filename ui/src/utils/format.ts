/**
 * Formatting utilities for numbers, dates, and text.
 */

/**
 * Format numbers with commas (e.g., 1234567 -> "1,234,567")
 */
export const formatNumber = (n: number, decimals = 0): string => {
  return n.toLocaleString("en-US", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
};

export function compactNumber(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 10_000) return `${Math.round(n / 1_000)}K`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toString();
}

/**
 * Format elapsed time (e.g., 65000 -> "1:05", 3723000 -> "1:02:03")
 */
export const formatElapsed = (ms: number): string => {
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (hours > 0) {
    return (
      hours +
      ":" +
      minutes.toString().padStart(2, "0") +
      ":" +
      seconds.toString().padStart(2, "0")
    );
  }
  return minutes + ":" + seconds.toString().padStart(2, "0");
};

/**
 * Check if text looks like markdown (has headers, lists, code blocks)
 */
export const looksLikeMarkdown = (text: string): boolean => {
  if (!text || text.length < 20) return false;
  const mdPatterns = [
    /^#{1,6}\s/m,
    /^\*\s|\d+\.\s/m,
    /```[\s\S]*```/,
    /\*\*[^*]+\*\*/,
    /\[[^\]]+\]\([^)]+\)/,
  ];
  return mdPatterns.some((p) => p.test(text));
};
