export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes}B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)}KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)}MB`;
}

export function shortAddress(addr: string): string {
  if (!addr || addr.length < 14) return addr || "-";
  return `${addr.slice(0, 7)}...${addr.slice(-5)}`;
}

export function statusColor(rate: number): string {
  if (rate >= 0.8) return "bg-green-400";
  if (rate >= 0.4) return "bg-yellow-400";
  return "bg-red-400";
}

export function rateTextColor(rate: number): string {
  if (rate >= 0.8) return "text-green-400";
  if (rate >= 0.4) return "text-yellow-400";
  return "text-red-400";
}

export function formatDate(iso: string | null): string {
  if (!iso) return "-";
  const d = new Date(iso);
  if (isNaN(d.getTime())) return "-";
  return d.toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}
