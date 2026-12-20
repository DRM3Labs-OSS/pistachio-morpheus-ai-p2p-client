/**
 * Marketplace Page - Provider-Centric View
 *
 * Shows all providers and bids. Testing bids (< 1 MOR/day) shown
 * with reduced opacity — no toggle needed.
 */

import { PageHeader } from "../../components/PageHeader";
import { MarketplaceIcon } from "../../components/nav/icons";
import { useMarketplace } from "./useMarketplace";
import { useLiveClock } from "./useLiveClock";
import { ProviderCard } from "./ProviderCard";
import {
  SoloProviderBanner,
  MarketplaceStatsBar,
  ProvenanceBar,
  CONTRACTS,
} from "./MarketplaceStatsBar";

export function Marketplace() {
  const m = useMarketplace();
  const liveTime = useLiveClock(m.data?.timestamp);

  if (m.loading) {
    return (
      <div className="flex items-center justify-center h-64">
        <div className="flex items-center gap-3">
          <div className="w-5 h-5 border-2 border-green-500 border-t-transparent rounded-full animate-spin" />
          <span className="text-stone-400">Loading marketplace data...</span>
        </div>
      </div>
    );
  }

  if (m.error) {
    return (
      <div className="space-y-6">
        <PageHeader icon={<MarketplaceIcon />} title="Marketplace" />
        <div className="bg-amber-900/20 border border-amber-500/30 p-4 flex items-center gap-3">
          <span className="w-2 h-2 rounded-full bg-amber-500 flex-shrink-0" />
          <div className="flex-1">
            <span className="text-amber-400 text-sm font-medium">
              Marketplace data loading
            </span>
            <p className="text-stone-500 text-xs mt-0.5">{m.error}</p>
          </div>
          <button
            onClick={() => window.location.reload()}
            className="text-xs text-stone-400 hover:text-white px-3 py-1 border border-stone-700 rounded flex-shrink-0"
          >
            Retry
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6 overflow-hidden">
      {/* Header */}
      <PageHeader icon={<MarketplaceIcon />} title="Marketplace">
        <div className="flex items-center gap-4 text-xs text-stone-500">
          <a
            href={`https://basescan.org/address/${CONTRACTS.diamond}`}
            target="_blank"
            rel="noopener noreferrer"
            className="text-cyan-400 hover:text-cyan-300"
          >
            Basescan ↗
          </a>
          <span>{liveTime}</span>
        </div>
      </PageHeader>

      {/* Solo provider banner — when only 1 production provider, show their details */}
      {m.productionProviders.length === 1 && (
        <SoloProviderBanner provider={m.productionProviders[0]} />
      )}

      {/* Stats + Filters */}
      <MarketplaceStatsBar
        data={m.data}
        stats={m.stats}
        allModels={m.allModels}
        modelProviderCounts={m.modelProviderCounts}
        selectedModel={m.selectedModel}
        setSelectedModel={m.setSelectedModel}
        expandAll={m.expandAll}
        collapseAll={m.collapseAll}
      />

      {/* Provenance metadata bar */}
      {m.data && <ProvenanceBar data={m.data} />}

      {/* Providers List */}
      <div className="space-y-3">
        {m.data?.providers
          .filter((provider) => {
            const visibleBids = m.filterAndDedupeBids(provider.bids);
            return visibleBids.length > 0;
          })
          .sort((a, b) => {
            const aHasProd = m.hasProductionBids(a);
            const bHasProd = m.hasProductionBids(b);
            if (aHasProd !== bHasProd) return bHasProd ? 1 : -1;
            return b.bidCount - a.bidCount;
          })
          .map((provider) => (
            <ProviderCard
              key={provider.address}
              provider={provider}
              dedupedBids={m.filterAndDedupeBids(provider.bids)}
              hasProd={m.hasProductionBids(provider)}
              isExpanded={m.expandedProviders.has(provider.address)}
              selectedModel={m.selectedModel}
              modelProviderCounts={m.modelProviderCounts}
              onToggle={m.toggleProvider}
            />
          ))}
      </div>
    </div>
  );
}
