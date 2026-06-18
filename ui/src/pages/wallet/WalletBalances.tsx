import { Card, CardContent } from "../../components/Card";
import { MorBucketGrid } from "../../components/MorBucketGrid";
import { type MorBuckets, formatMor } from "../../lib/morBuckets";

const formatBalance = (value: string | undefined) => {
  if (!value || value === "unknown") return "...";
  return value;
};

// MOR bucket grid + ETH / active sessions / total-USD summary cards.
export function WalletBalances({
  morBuckets,
  viewMode,
  eth,
  activeSessionCount,
  morPrice,
}: {
  morBuckets: MorBuckets;
  viewMode: "inference" | "admin";
  eth: string | undefined;
  activeSessionCount: number;
  morPrice: number | null;
}) {
  return (
    <div className="space-y-3">
      <MorBucketGrid buckets={morBuckets} viewMode={viewMode} />
      <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
        <Card>
          <CardContent className="px-4 py-3">
            <div className="text-[10px] uppercase tracking-wider text-stone-500 mb-1">
              ETH
            </div>
            <div className="text-lg font-bold text-blue-400">
              {formatBalance(eth)}
            </div>
            <div className="text-stone-600 text-[10px]">
              For gas on restakes
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="px-4 py-3">
            <div className="text-[10px] uppercase tracking-wider text-stone-500 mb-1">
              Active Sessions
            </div>
            <div
              className={`text-lg font-bold ${activeSessionCount > 0 ? "text-amber-400" : "text-stone-600"}`}
            >
              {activeSessionCount}
            </div>
            <div className="text-stone-600 text-[10px]">
              MOR locked as collateral (returned on close)
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="px-4 py-3">
            <div className="text-[10px] uppercase tracking-wider text-stone-500 mb-1">
              Total USD
            </div>
            <div className="text-lg font-bold text-white">
              {morBuckets.total > 0 && morPrice
                ? `$${(morBuckets.total * morPrice).toFixed(2)}`
                : morPrice
                  ? "$0.00"
                  : "..."}
            </div>
            <div className="text-stone-600 text-[10px]">
              Based on {formatMor(morBuckets.total)} MOR
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
