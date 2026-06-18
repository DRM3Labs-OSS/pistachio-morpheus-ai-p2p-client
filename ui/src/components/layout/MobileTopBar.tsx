import type { WalletInfo } from "../../types";
import type { MorBuckets } from "../../lib/morBuckets";
import { formatMor } from "../../lib/morBuckets";
import { truncBal } from "./helpers";
import type { SdkStatus } from "./useSdkHealth";

interface Props {
  sidebarOpen: boolean;
  setSidebarOpen: (open: boolean) => void;
  wallet: WalletInfo | null;
  walletBreakdownTitle: string;
  morBuckets: MorBuckets;
  sdkStatus: SdkStatus;
}

export function MobileTopBar({
  sidebarOpen,
  setSidebarOpen,
  wallet,
  walletBreakdownTitle,
  morBuckets,
  sdkStatus,
}: Props) {
  return (
    <div className="lg:hidden fixed top-0 left-0 right-0 h-14 bg-stone-800 border-b border-stone-700 z-30 flex items-center px-4 gap-3">
      <button
        onClick={() => setSidebarOpen(!sidebarOpen)}
        className="text-stone-300 hover:text-white p-1"
      >
        <svg
          className="w-6 h-6"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          {sidebarOpen ? (
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M6 18L18 6M6 6l12 12"
            />
          ) : (
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M4 6h16M4 12h16M4 18h16"
            />
          )}
        </svg>
      </button>
      <img
        src="/logos/drm3-icon-transparent-white-consumer-128.png"
        alt="DRM3"
        className="w-7 h-7"
      />
      <span className="text-white font-bold text-sm">Pistachio</span>
      <span className="text-[9px] font-bold uppercase tracking-wider text-amber-400/70 border border-amber-400/30 px-1.5 py-0.5 rounded ml-1">
        Alpha
      </span>
      <div className="ml-auto flex items-center gap-3">
        {wallet && (
          <>
            <span
              className="text-white font-mono text-xs font-bold"
              title={walletBreakdownTitle}
            >
              {morBuckets.total > 0
                ? `${formatMor(morBuckets.total)} MOR total`
                : `${truncBal(wallet.balance)} MOR`}
            </span>
            {wallet.balanceSource === "chain_partial" && (
              <span
                className="px-1.5 py-0.5 rounded text-[9px] font-mono uppercase tracking-wider border text-cyan-400 border-cyan-500/40 bg-cyan-500/10"
                title="Chain read degraded. Showing a recent chain snapshot. See Wallet page for details."
              >
                partial
              </span>
            )}
          </>
        )}
        <span
          className={`w-2 h-2 rounded-full ${
            sdkStatus === "online"
              ? "bg-green-500"
              : sdkStatus === "degraded"
                ? "bg-yellow-500 animate-pulse"
                : sdkStatus === "offline"
                  ? "bg-red-500"
                  : "bg-stone-500 animate-pulse"
          }`}
        />
      </div>
    </div>
  );
}
