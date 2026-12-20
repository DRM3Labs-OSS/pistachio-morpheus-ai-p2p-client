/** Truncate a balance string for compact display (e.g. "1.2K", "3.4M"). */
export const truncBal = (val: string | undefined) => {
  if (!val || val === "unknown") return "--";
  const n = parseFloat(val);
  if (isNaN(n)) return "--";
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 10_000) return `${(n / 1_000).toFixed(1)}K`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(2)}K`;
  return n.toFixed(2);
};
