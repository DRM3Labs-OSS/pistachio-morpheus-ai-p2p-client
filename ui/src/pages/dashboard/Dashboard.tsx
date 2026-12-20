import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { useDataStore } from "../../stores/dataStore";
import { buildMorBuckets } from "../../lib/morBuckets";
import { MorBucketGrid } from "../../components/MorBucketGrid";
import { PageHeader } from "../../components/PageHeader";
import { DashboardIcon } from "../../components/nav/icons";
import { buildCards } from "./cards";
import { WalletStatusBar } from "./WalletStatusBar";
import { CardGrid } from "./CardGrid";

export function Dashboard() {
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const origin =
    typeof window !== "undefined" ? window.location.origin : "http://localhost:19377";
  const openaiBase = `${origin}/inference/v1`;
  const anthropicBase = `${origin}/inference`;

  const copyEndpoint = (key: string, value: string) => {
    navigator.clipboard?.writeText(value).catch(() => {});
    setCopiedKey(key);
    window.setTimeout(() => setCopiedKey((k) => (k === key ? null : k)), 1800);
  };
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
    <div className="space-y-5 max-w-full overflow-hidden animate-fade-in">
      <PageHeader icon={<DashboardIcon />} title="Dashboard" />

      <WalletStatusBar
        walletAddress={walletAddress}
        chainHealth={chainHealth}
        health={health}
      />

      {error && (
        <div className="rounded-lg border border-red-500/30 bg-red-950/20 p-4">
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

      {/* P2P Client & Local AI Gateway Appliance Strip */}
      <div className="rounded-lg border border-stone-700/60 bg-stone-900/80 p-4 sm:p-5 flex flex-col lg:flex-row lg:items-center lg:justify-between gap-4">
        <div className="space-y-1 min-w-0">
          <div className="flex items-center gap-2">
            <span
              className={`w-2 h-2 rounded-full flex-shrink-0 ${totalLanes > 0 ? "bg-green-500" : "bg-amber-400"}`}
            />
            <h2 className="text-sm font-semibold text-white">
              Morpheus P2P Client &amp; AI Gateway
            </h2>
            <span className="text-[11px] font-mono text-stone-400 bg-stone-800 border border-stone-700/70 rounded px-2 py-0.5">
              {totalLanes > 0
                ? `${totalLanes} active ${totalLanes === 1 ? "lane" : "lanes"}`
                : "No active lanes"}
            </span>
          </div>
          <p className="text-xs text-stone-400 leading-relaxed">
            Direct Base chain staking and P2P provider inference. Chat here or
            point any OpenAI / Anthropic client at your local gateway below.
          </p>
          <div className="flex flex-wrap items-center gap-2 pt-1.5">
            <button
              type="button"
              onClick={() => copyEndpoint("openai", openaiBase)}
              className="inline-flex items-center gap-2 text-xs font-mono bg-stone-950/80 hover:bg-stone-800 border border-stone-700/70 rounded px-2.5 py-1 text-stone-300 transition-colors duration-150"
              title="Copy OpenAI-compatible base URL"
            >
              <span className="text-stone-500 font-sans text-[10px] uppercase tracking-wider">
                OpenAI
              </span>
              <span className="truncate max-w-[240px] sm:max-w-none">
                {openaiBase}
              </span>
              <span className="text-green-400 font-sans text-[10px]">
                {copiedKey === "openai" ? "Copied" : "Copy"}
              </span>
            </button>
            <button
              type="button"
              onClick={() =>
                copyEndpoint(
                  "anthropic",
                  `ANTHROPIC_BASE_URL=${anthropicBase}`,
                )
              }
              className="inline-flex items-center gap-2 text-xs font-mono bg-stone-950/80 hover:bg-stone-800 border border-stone-700/70 rounded px-2.5 py-1 text-stone-300 transition-colors duration-150"
              title="Copy Anthropic / Claude Code base URL"
            >
              <span className="text-stone-500 font-sans text-[10px] uppercase tracking-wider">
                Anthropic
              </span>
              <span className="truncate max-w-[220px] sm:max-w-none">
                {anthropicBase}
              </span>
              <span className="text-green-400 font-sans text-[10px]">
                {copiedKey === "anthropic" ? "Copied" : "Copy"}
              </span>
            </button>
          </div>
        </div>
        <div className="flex items-center gap-2.5 flex-shrink-0">
          <Link
            to={`/${viewMode}/chat`}
            className="inline-flex items-center justify-center px-4 py-2 rounded-md text-xs font-semibold bg-green-600 hover:bg-green-500 text-white transition-all duration-150 active:scale-[0.99]"
          >
            Open Chat
          </Link>
          <Link
            to={`/${viewMode}/sessions`}
            className="inline-flex items-center justify-center px-4 py-2 rounded-md text-xs font-medium bg-stone-800 hover:bg-stone-700 border border-stone-700 text-stone-200 transition-all duration-150 active:scale-[0.99]"
          >
            {totalLanes > 0 ? "Manage Sessions" : "Stake a Session"}
          </Link>
        </div>
      </div>

      {/* Navigation cards — 1 col mobile, 2 col tablet, 3 col desktop */}
      <CardGrid cards={cards} />
    </div>
  );
}
