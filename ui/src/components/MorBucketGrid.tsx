import { Link } from "react-router-dom";
import type { MorBuckets } from "../lib/morBuckets";
import { formatMor } from "../lib/morBuckets";
import { MOR_COLORS } from "../lib/morColors";

interface MorBucketGridProps {
  buckets: MorBuckets;
  viewMode: "admin" | "inference";
  compact?: boolean;
  showTotal?: boolean;
}

const bucketMeta = [
  {
    key: "wallet",
    label: "Wallet",
    title: "MOR in the wallet, available to stake or transfer.",
    color: MOR_COLORS.wallet,
    to: null,
  },
  {
    key: "staked",
    label: "Staked",
    title: "MOR locked in active inference sessions.",
    color: MOR_COLORS.staked,
    to: "sessions",
  },
  {
    key: "reclaimable",
    label: "Reclaim",
    title: "MOR in expired sessions. Close these to return MOR to your wallet.",
    color: MOR_COLORS.reclaimable,
    to: "sessions",
  },
  {
    key: "locked",
    label: "Locked",
    title:
      "MOR in 24h contract hold after close. Returns to wallet automatically.",
    color: MOR_COLORS.locked,
    to: "wallet",
  },
] as const;

function Skeleton({ compact }: { compact: boolean }) {
  return (
    <span
      aria-hidden="true"
      className={`inline-block rounded bg-stone-700/60 animate-pulse ${compact ? "h-5 w-14" : "h-7 w-20"}`}
    />
  );
}

function Operator({ symbol, compact }: { symbol: string; compact: boolean }) {
  return (
    <div
      className={`flex items-center justify-center ${compact ? "px-0.5" : "px-1"}`}
    >
      <span
        className={`font-mono font-bold text-stone-500 select-none ${compact ? "text-sm" : "text-base"}`}
      >
        {symbol}
      </span>
    </div>
  );
}

export function MorBucketGrid({
  buckets,
  viewMode,
  compact = false,
  showTotal = true,
}: MorBucketGridProps) {
  const baseCell = compact
    ? "px-2 py-2 flex flex-col items-center min-w-0 overflow-hidden flex-1"
    : "px-2 py-3 sm:px-3 sm:py-4 flex flex-col items-center min-w-0 overflow-hidden flex-1";
  const valueClass = compact ? "text-sm sm:text-base" : "text-sm sm:text-lg";

  const renderCell = (meta: (typeof bucketMeta)[number]) => {
    const value = buckets[meta.key];
    const ready = buckets.ready[meta.key];
    const content = (
      <>
        {ready ? (
          <span
            className={`${valueClass} font-bold font-mono leading-tight truncate max-w-full ${value > 0 ? meta.color : "text-stone-600"}`}
          >
            {formatMor(value)}
          </span>
        ) : (
          <Skeleton compact={compact} />
        )}
        <span className="text-[10px] uppercase tracking-wider text-stone-500 mt-0.5 truncate max-w-full">
          {meta.label}
        </span>
      </>
    );

    if (!meta.to) {
      return (
        <div key={meta.key} className={baseCell} title={meta.title}>
          {content}
        </div>
      );
    }

    return (
      <Link
        key={meta.key}
        to={`/${viewMode}/${meta.to}`}
        className={`${baseCell} hover:bg-stone-800/40 transition-colors`}
        title={meta.title}
      >
        {content}
      </Link>
    );
  };

  return (
    <div className="flex items-stretch rounded-lg overflow-hidden border border-stone-700/60 bg-stone-900/80 shadow-sm shadow-black/20">
      {bucketMeta.map((meta, i) => (
        <div key={meta.key} className="contents">
          {i > 0 && <Operator symbol="+" compact={compact} />}
          {renderCell(meta)}
        </div>
      ))}
      {showTotal && (
        <>
          <Operator symbol="=" compact={compact} />
          <div
            className={baseCell}
            title="Wallet + staked + reclaimable + locked MOR."
          >
            {buckets.ready.total ? (
              <span
                className={`${valueClass} font-bold font-mono ${MOR_COLORS.total} leading-tight truncate max-w-full`}
              >
                {formatMor(buckets.total)}
              </span>
            ) : (
              <Skeleton compact={compact} />
            )}
            <span className="text-[10px] uppercase tracking-wider text-stone-500 mt-0.5">
              Total
            </span>
          </div>
        </>
      )}
    </div>
  );
}
