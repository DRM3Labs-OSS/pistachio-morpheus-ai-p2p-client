import { useEffect } from "react";
import { useDataStore } from "../../stores/dataStore";
import { buildMorBuckets } from "../../lib/morBuckets";
import { MorBucketGrid } from "../../components/MorBucketGrid";
import { PageHeader } from "../../components/PageHeader";
import { DashboardIcon } from "../../components/nav/icons";
import { buildCards } from "./cards";
import { WalletStatusBar } from "./WalletStatusBar";
import { CardGrid } from "./CardGrid";

export function Dashboard() {
  const {
    models,
    wallet,
    sessions,
    health,
    loading,
    error,
    totalLanes,
    stakedModelCount,
    chainHealth,
    viewMode,
    refresh,
    sdkStatus,
    expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    chainAccounting,
  } = useDataStore();
  const morBuckets = buildMorBuckets({
    wallet,
    sessions,
    reclaimableMor: expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    accounting: chainAccounting,
  });
  const walletAddress = wallet?.address || sdkStatus?.walletAddress;

  useEffect(() => {
    refresh();
    const onFocus = () => refresh();
    const onVis = () => {
      if (document.visibilityState === "visible") refresh();
    };
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVis);
    };
  }, [refresh]);

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <div className="text-stone-500 font-medium">Loading...</div>
      </div>
    );
  }

  const providers = (health?.extended || health?.cache)?.providers;
  const bids = (health?.extended || health?.cache)?.bids ?? 0;
  const cards = buildCards({
    viewMode,
    totalModels: models.length,
    providers,
    bids,
    totalLanes,
    stakedModelCount,
  });

  return (
    <div className="space-y-5 max-w-full overflow-hidden">
      <PageHeader icon={<DashboardIcon />} title="Dashboard" />

      <WalletStatusBar
        walletAddress={walletAddress}
        chainHealth={chainHealth}
        health={health}
      />

      {error && (
        <div className="border border-red-500/30 bg-red-950/20 p-4">
          <div className="flex items-center gap-3 text-red-400">
            <svg
              className="w-5 h-5 flex-shrink-0"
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
            <div className="text-sm">{error}</div>
          </div>
        </div>
      )}

      {walletAddress && (
        <MorBucketGrid buckets={morBuckets} viewMode={viewMode} />
      )}

      {/* Navigation cards — 1 col mobile, 2 col tablet, 3 col desktop */}
      <CardGrid cards={cards} />
    </div>
  );
}
