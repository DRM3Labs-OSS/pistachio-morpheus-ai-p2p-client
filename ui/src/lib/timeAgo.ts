/**
 * Format a date as relative time (e.g., "5 seconds ago", "2 minutes ago")
 */
export function timeAgo(date: Date | null): string {
  if (!date) return "never";

  const now = new Date();
  const seconds = Math.floor((now.getTime() - date.getTime()) / 1000);

  if (seconds < 5) return "just now";
  if (seconds < 60) return `${seconds}s ago`;

  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;

  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;

  const days = Math.floor(hours / 24);
  return `${days}d ago`;
}

/**
 * Format time until a future date (e.g., "5d 3h", "2h 30m")
 * Shows two units for better precision
 */
export function timeUntil(date: Date | string | null): string {
  if (!date) return "unknown";

  const target = typeof date === "string" ? new Date(date) : date;
  const now = new Date();
  const seconds = Math.floor((target.getTime() - now.getTime()) / 1000);

  if (seconds < 0) return "expired";
  if (seconds < 60) return `${seconds}s`;

  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m`;

  const hours = Math.floor(minutes / 60);
  const remainingMinutes = minutes % 60;
  if (hours < 24) {
    // Show hours + minutes if less than a day
    return remainingMinutes > 0
      ? `${hours}h ${remainingMinutes}m`
      : `${hours}h`;
  }

  const days = Math.floor(hours / 24);
  const remainingHours = hours % 24;
  // Show days + hours for better precision
  return remainingHours > 0 ? `${days}d ${remainingHours}h` : `${days}d`;
}
