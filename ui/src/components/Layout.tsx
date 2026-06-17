import { useEffect, useState } from "react";
import { useLocation } from "react-router-dom";
import { useDataStore } from "../stores/dataStore";
import { buildMorBuckets, formatMor } from "../lib/morBuckets";
import { AlertBanner } from "./AlertBanner";
import { ApiKeyBanner } from "./ApiKeyGate";
import UpdateModal from "./UpdateModal";
import UpdateBanner from "./UpdateBanner";
import { useSdkHealth } from "./layout/useSdkHealth";
import { useTokenPrices, useTelemetryCount } from "./layout/useLayoutPolls";
import { MobileTopBar } from "./layout/MobileTopBar";
import { SidebarNav } from "./layout/SidebarNav";
import { QuickLinks } from "./layout/QuickLinks";
import { WalletCard } from "./layout/WalletCard";
import { ChainStatus } from "./layout/ChainStatus";
import { OfflineScreen } from "./layout/OfflineScreen";
import { Footer } from "./layout/Footer";

// Re-exported so existing `import { lastSuccessfulHealthCheck } from "./Layout"`
// continues to resolve. The live value lives in the health hook module.
export { lastSuccessfulHealthCheck } from "./layout/useSdkHealth";

export function Layout({ children }: { children: React.ReactNode }) {
  const location = useLocation();
  const sdkStatus = useSdkHealth();
  const [sidebarOpen, setSidebarOpen] = useState(false);

  useTokenPrices();

  // Close sidebar on route change (mobile)
  useEffect(() => {
    setSidebarOpen(false);
  }, [location.pathname]);

  const wallet = useDataStore((s) => s.wallet);
  const sessions = useDataStore((s) => s.sessions);
  const expiredReclaimableMor = useDataStore((s) => s.expiredReclaimableMor);
  const sessionsHydrated = useDataStore((s) => s.sessionsHydrated);
  const expiredHydrated = useDataStore((s) => s.expiredHydrated);
  // 2026-04-27: Pass chainAccounting so header/sidebar use the same single source
  // of truth as Dashboard/Wallet pages. Without this, Layout fell back to stitching
  // from separate endpoints which could show different totals.
  const chainAccounting = useDataStore((s) => s.chainAccounting);
  const morBuckets = buildMorBuckets({
    wallet,
    sessions,
    reclaimableMor: expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    accounting: chainAccounting,
  });
  // Single mode — no inference/admin toggle. All pages under /admin.
  const totalLanes = useDataStore((s) => s.totalLanes);
  const autoReclaimEnabled = useDataStore((s) => s.autoReclaimEnabled);
  const sdkStatusData = useDataStore((s) => s.sdkStatus);

  const telemetryCount = useTelemetryCount();

  const badgeFor = (label: string): number | undefined => {
    if (label === "Sessions" && totalLanes > 0) return totalLanes;
    if (label === "Telemetry" && telemetryCount > 0) return telemetryCount;
    return undefined;
  };

  const walletBreakdownTitle = morBuckets.ready.total
    ? `Wallet ${formatMor(morBuckets.wallet)} MOR, staked ${formatMor(morBuckets.staked)} MOR, reclaimable ${formatMor(morBuckets.reclaimable)} MOR, locked ${formatMor(morBuckets.locked)} MOR. Total ${formatMor(morBuckets.total)} MOR.`
    : "MOR accounting is still loading.";

  return (
    <div className="h-screen overflow-hidden bg-stone-900">
      {/* Mobile top bar */}
      <MobileTopBar
        sidebarOpen={sidebarOpen}
        setSidebarOpen={setSidebarOpen}
        wallet={wallet}
        walletBreakdownTitle={walletBreakdownTitle}
        morBuckets={morBuckets}
        sdkStatus={sdkStatus}
      />

      {/* Backdrop overlay (mobile) */}
      {sidebarOpen && (
        <div
          className="lg:hidden fixed inset-0 bg-black/60 z-30"
          onClick={() => setSidebarOpen(false)}
        />
      )}

      {/* Sidebar */}
      <aside
        className={`fixed inset-y-0 left-0 w-64 bg-stone-800 border-r border-stone-700 z-40 transition-transform duration-200 ease-in-out flex flex-col ${
          sidebarOpen ? "translate-x-0" : "-translate-x-full"
        } lg:translate-x-0`}
      >
        <div className="p-4 border-b border-stone-700 flex-shrink-0">
          <div className="flex items-center gap-3">
            <img
              src="/logos/drm3-icon-transparent-white-consumer-128.png"
              alt="DRM3"
              className="w-8 h-8"
            />
            <span className="text-lg font-bold text-white">Pistachio</span>
            <span className="text-[9px] font-bold uppercase tracking-wider text-amber-400/70 border border-amber-400/30 px-1.5 py-0.5 rounded ml-1">
              Alpha
            </span>
          </div>
        </div>

        <SidebarNav currentPath={location.pathname} badgeFor={badgeFor} />

        {/* Quick links + Wallet at bottom */}
        <div className="flex-shrink-0 px-3 pb-3 pt-2 space-y-2 border-t border-stone-700/30">
          {/* Icon row: Settings, API, Docs */}
          <QuickLinks currentPath={location.pathname} />

          {/* Wallet card */}
          {wallet && (
            <WalletCard
              wallet={wallet}
              walletBreakdownTitle={walletBreakdownTitle}
              morBuckets={morBuckets}
            />
          )}

          {/* Chain status */}
          <ChainStatus
            sdkStatus={sdkStatus}
            autoReclaimEnabled={autoReclaimEnabled}
          />
        </div>
      </aside>

      {/* Main content */}
      <main className="lg:pl-64 h-screen flex flex-col overflow-hidden pt-14 lg:pt-0">
        <ApiKeyBanner />
        {sdkStatusData?.version && !sdkStatusData?.isGateway && (
          <UpdateBanner currentVersion={sdkStatusData.version} />
        )}
        <AlertBanner />
        {sdkStatus === "offline" ? (
          <OfflineScreen />
        ) : (
          <div
            className={`flex-1 ${location.pathname.endsWith("/chat") ? "overflow-hidden flex flex-col" : "overflow-y-auto overflow-x-hidden flex flex-col"} px-2 sm:px-6 lg:px-8 py-4 lg:py-6`}
          >
            <div
              className={
                location.pathname.endsWith("/chat")
                  ? "flex-1 min-h-0 flex flex-col"
                  : "flex-1"
              }
            >
              {children}
            </div>
            {!location.pathname.endsWith("/chat") && (
              <Footer version={sdkStatusData?.version} />
            )}
          </div>
        )}
      </main>

      {/* Version update notification — only in local install mode, not hosted gateway demo.
          Gateway users can't self-update and see the hosted instance version which is managed by DRM3. */}
      {sdkStatusData?.version && !sdkStatusData?.isGateway && (
        <UpdateModal currentVersion={sdkStatusData.version} />
      )}
    </div>
  );
}
