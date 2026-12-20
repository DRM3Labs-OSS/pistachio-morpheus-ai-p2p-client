import { Card, CardContent } from "../../components/Card";
import { PageHeader } from "../../components/PageHeader";
import { ModelsIcon } from "../../components/nav/icons";
import { TestModal, ContextProbeModal, StakeModal } from "./ModelModals";
import { ModelFilters } from "./ModelFilters";
import { ProviderCard } from "./ProviderCard";
import { useMarketplace } from "./useMarketplace";

export function Models() {
  const {
    navigate,
    storeModels,
    storeLoading,
    viewMode,
    sessionsHydrated,
    marketplace,
    marketplaceLoading,
    search,
    setSearch,
    speedFilter,
    setSpeedFilter,
    expandedProviders,
    testModel,
    setTestModel,
    testResult,
    showStakeModal,
    setShowStakeModal,
    stakeModel,
    showExcluded,
    setShowExcluded,
    contextProbe,
    enrichProvider,
    filterModels,
    stats,
    sortedProviders,
    runModelTest,
    handleAutoStake,
    runContextProbe,
    toggleProvider,
    expandAll,
    collapseAll,
  } = useMarketplace();

  if (storeLoading || marketplaceLoading) {
    return (
      <div className="flex items-center justify-center h-64">
        <div className="text-stone-500">Loading models...</div>
      </div>
    );
  }

  if (!marketplace || marketplace.providers.length === 0) {
    return (
      <div className="space-y-6">
        <PageHeader icon={<ModelsIcon />} title="Models" />
        <Card>
          <CardContent className="py-12 text-center text-stone-500">
            No marketplace data available
          </CardContent>
        </Card>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <PageHeader icon={<ModelsIcon />} title="Model Bids">
        <div className="flex items-center gap-4 text-sm text-stone-500">
          <span>
            Network totals: {stats.productionProviders} providers, {stats.uniqueModels} unique
            models, {stats.totalModels} total offerings
          </span>
          <a
            href="https://basescan.org/address/0x6aBE1d282f72B474E54527D93b979A4f64d3030a"
            target="_blank"
            rel="noopener noreferrer"
            className="text-cyan-400 hover:text-cyan-300 text-xs"
          >
            Basescan ↗
          </a>
        </div>
      </PageHeader>

      <ModelFilters
        search={search}
        onSearchChange={setSearch}
        speedFilter={speedFilter}
        onSpeedFilterChange={setSpeedFilter}
        showExcluded={showExcluded}
        onToggleExcluded={() => setShowExcluded(!showExcluded)}
        onExpandAll={expandAll}
        onCollapseAll={collapseAll}
      />

      {/* Providers */}
      <div className="space-y-3">
        {sortedProviders.map((provider) => {
          const enriched = enrichProvider(provider);
          const filtered = filterModels(enriched);
          if (filtered.length === 0) return null;

          return (
            <ProviderCard
              key={provider.address}
              provider={provider}
              filtered={filtered}
              isExpanded={expandedProviders.has(provider.address)}
              sessionsHydrated={sessionsHydrated}
              contextProbe={contextProbe}
              onToggle={toggleProvider}
              onTestModel={runModelTest}
              onContextProbe={runContextProbe}
            />
          );
        })}
      </div>

      <TestModal
        testModel={testModel}
        testResult={testResult}
        models={storeModels}
        onClose={() => setTestModel(null)}
        onTestModel={runModelTest}
        onAutoStake={handleAutoStake}
      />

      <ContextProbeModal models={storeModels} onAutoStake={handleAutoStake} />

      <StakeModal
        isOpen={showStakeModal}
        stakeModel={stakeModel}
        viewMode={viewMode}
        onClose={() => setShowStakeModal(false)}
        onNavigate={(path) => navigate(path)}
      />
    </div>
  );
}
