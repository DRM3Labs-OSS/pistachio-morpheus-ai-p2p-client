import { useState, useEffect } from "react";
import { Card, CardContent } from "../../components/Card";
import { PageHeader } from "../../components/PageHeader";
import { WalletIcon } from "../../components/nav/icons";
import { useDataStore } from "../../stores/dataStore";
import { walletApi, morPriceApi } from "../../api/client";
import { totalActiveSessions } from "../../lib/sessionAggregates";
import { buildMorBuckets } from "../../lib/morBuckets";
import { WalletAddressCard } from "./WalletAddressCard";
import { WalletBalances } from "./WalletBalances";
import { StakesOnHoldCard } from "./StakesOnHoldCard";

export function Wallet() {
  const {
    wallet,
    sessions,
    loading,
    error,
    refreshWallet,
    sdkStatus,
    expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    chainAccounting,
    refresh,
  } = useDataStore();
  const activeSessionCount = totalActiveSessions(sessions);
  const morBuckets = buildMorBuckets({
    wallet,
    sessions,
    reclaimableMor: expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    accounting: chainAccounting,
  });
  const [withdrawing, setWithdrawing] = useState(false);
  const [withdrawResult, setWithdrawResult] = useState<{
    success: boolean;
    message: string;
  } | null>(null);
  const [morPrice, setMorPrice] = useState<number | null>(null);
  const [morChange24h, setMorChange24h] = useState<number | null>(null);

  useEffect(() => {
    refresh();
    morPriceApi.get().then((r) => {
      if (r.ok && r.data && r.data.usd > 0) {
        setMorPrice(r.data.usd);
        if (r.data.change24h != null) setMorChange24h(r.data.change24h);
      }
    });
  }, [refresh]);

  const stakesAvailable = parseFloat(wallet?.stakesAvailable || "0");
  const stakesOnHold = parseFloat(wallet?.stakesOnHold || "0");
  const hasStakesOnHold = stakesAvailable > 0 || stakesOnHold > 0;

  const handleWithdraw = async () => {
    setWithdrawing(true);
    setWithdrawResult(null);
    try {
      const result = await walletApi.withdrawStakes();
      if (result.ok && result.data) {
        setWithdrawResult({
          success: true,
          message: `Withdrew ${result.data.withdrawn} MOR! Tx: ${result.data.txHash.slice(0, 10)}...`,
        });
        refreshWallet();
      } else {
        setWithdrawResult({
          success: false,
          message: result.error || "Withdraw failed",
        });
      }
    } catch (err) {
      setWithdrawResult({
        success: false,
        message: err instanceof Error ? err.message : "Unknown error",
      });
    } finally {
      setWithdrawing(false);
    }
  };

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <div className="text-stone-500">Loading wallet...</div>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {/* Header */}
      <PageHeader icon={<WalletIcon />} title="Wallet">
        {morPrice && (
          <div className="text-right">
            <div className="text-stone-400 text-xs uppercase">MOR Price</div>
            <div className="text-xl font-bold text-green-400">
              ${morPrice.toFixed(2)}
            </div>
            {morChange24h != null && (
              <div
                className={`text-xs font-medium ${morChange24h >= 0 ? "text-green-400" : "text-red-400"}`}
              >
                {morChange24h >= 0 ? "+" : ""}
                {morChange24h.toFixed(1)}% 24h
              </div>
            )}
          </div>
        )}
      </PageHeader>

      {error ? (
        <Card className="border-red-500/50">
          <CardContent className="py-6">
            <div className="flex items-center gap-3 text-red-400">
              <svg
                className="w-6 h-6"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth={2}
                  d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"
                />
              </svg>
              <div>
                <div className="font-medium">Wallet Error</div>
                <div className="text-sm text-red-300">{error}</div>
              </div>
            </div>
          </CardContent>
        </Card>
      ) : wallet ? (
        <>
          <WalletAddressCard address={wallet.address} />

          <WalletBalances
            morBuckets={morBuckets}
            viewMode={sdkStatus?.isGateway ? "inference" : "admin"}
            eth={wallet.eth}
            activeSessionCount={activeSessionCount}
            morPrice={morPrice}
          />

          {hasStakesOnHold && (
            <StakesOnHoldCard
              stakesAvailable={stakesAvailable}
              stakesOnHold={stakesOnHold}
              withdrawing={withdrawing}
              withdrawResult={withdrawResult}
              onWithdraw={handleWithdraw}
            />
          )}

          {/* Network Info */}
          <div className="flex items-center gap-3 px-1 text-[10px] text-stone-600">
            <span>Base (Chain ID: 8453)</span>
            <span>&middot;</span>
            <a
              href="https://basescan.org/token/0x7431aDa8a591C955a994a21710752EF9b882b8e3"
              target="_blank"
              rel="noopener noreferrer"
              className="hover:text-stone-400 font-mono"
            >
              MOR 0x7431aDa8...b8e3
            </a>
          </div>
        </>
      ) : null}
    </div>
  );
}
