import { Card, CardContent, CardHeader } from "../../components/Card";
import { MOR_COLORS } from "../../lib/morColors";

// "Stakes On Hold" card: available-to-withdraw vs 24h-locked, with withdraw action.
export function StakesOnHoldCard({
  stakesAvailable,
  stakesOnHold,
  withdrawing,
  withdrawResult,
  onWithdraw,
}: {
  stakesAvailable: number;
  stakesOnHold: number;
  withdrawing: boolean;
  withdrawResult: { success: boolean; message: string } | null;
  onWithdraw: () => void;
}) {
  return (
    <Card className="border-purple-500/30">
      <CardHeader title="Stakes On Hold" />
      <CardContent>
        <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
          <div className="space-y-3">
            <div className="flex flex-col sm:flex-row sm:items-center gap-4 sm:gap-6">
              <div>
                <div className="text-stone-400 text-sm">
                  Available to Withdraw
                </div>
                <div className={`text-2xl font-bold ${MOR_COLORS.wallet}`}>
                  {stakesAvailable.toFixed(4)} MOR
                </div>
              </div>
              <div>
                <div className="text-stone-400 text-sm">
                  Still Locked (24-hour hold)
                </div>
                <div className={`text-2xl font-bold ${MOR_COLORS.locked}`}>
                  {stakesOnHold.toFixed(4)} MOR
                </div>
              </div>
            </div>
            <p className="text-stone-500 text-xs">
              Disputed session closes lock MOR for 24 hours (protocol-level
              anti-fraud delay). Normal closes bypass the hold.
            </p>
            {withdrawResult && (
              <div
                className={`text-sm ${withdrawResult.success ? "text-green-400" : "text-red-400"}`}
              >
                {withdrawResult.message}
              </div>
            )}
          </div>
          <button
            onClick={onWithdraw}
            disabled={withdrawing || stakesAvailable === 0}
            className="px-5 py-2.5 bg-green-600 hover:bg-green-500 disabled:bg-stone-700 disabled:text-stone-500 text-white text-sm font-medium transition-colors flex-shrink-0"
          >
            {withdrawing
              ? "Withdrawing..."
              : `Withdraw ${stakesAvailable.toFixed(2)} MOR`}
          </button>
        </div>
      </CardContent>
    </Card>
  );
}
