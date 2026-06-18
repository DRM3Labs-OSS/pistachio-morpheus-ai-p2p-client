// Small presentational badges shared across the ModelSelector trigger and rows.

// Stake badge component
export const StakeBadge = ({
  lanes,
  live,
  blocked,
  size = "sm",
}: {
  lanes: number;
  live?: number;
  blocked?: boolean;
  size?: "sm" | "md";
}) => {
  const isStaked = (live ?? lanes) > 0;
  const baseClasses =
    size === "md"
      ? "px-2 py-0.5 text-xs font-bold rounded"
      : "px-1.5 py-0.5 text-[10px] font-bold rounded";

  // Blocked provider - show warning even if staked
  if (blocked) {
    return (
      <span
        className={`${baseClasses} bg-orange-500/20 text-orange-400 border border-orange-500/30`}
      >
        ⚠️ blocked
      </span>
    );
  }

  if (isStaked) {
    return (
      <span
        className={`${baseClasses} bg-green-500/20 text-green-400 border border-green-500/30`}
      >
        {lanes}x
      </span>
    );
  }
  return (
    <span
      className={`${baseClasses} bg-red-500/10 text-red-400/70 border border-red-500/20`}
    >
      unstaked
    </span>
  );
};

// Context badge — hidden entirely when context is unknown (0 or negative).
// Rendering "0K" on rows with no known context was misread as a stakes
// count / click-me affordance.
export const ContextBadge = ({ context }: { context: number }) => {
  if (!context || context <= 0) return null;
  const ctxK = Math.round(context / 1000);
  return (
    <span className="px-1.5 py-0.5 text-[10px] font-medium rounded bg-blue-500/10 text-blue-400/70 border border-blue-500/20">
      {ctxK}K
    </span>
  );
};
