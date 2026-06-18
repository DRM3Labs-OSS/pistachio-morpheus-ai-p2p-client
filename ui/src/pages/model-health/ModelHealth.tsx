import { useState } from "react";
import { ConfirmModal } from "../../components/ConfirmModal";
import { useModelHealth } from "./useModelHealth";
import { ModelHealthHeader } from "./ModelHealthHeader";
import { ModelHealthFilters } from "./ModelHealthFilters";
import { ModelHealthStats, ModelHealthTable } from "./ModelHealthTable";

export function ModelHealth() {
  const h = useModelHealth();
  const [showClearConfirm, setShowClearConfirm] = useState(false);

  return (
    <div className="space-y-4">
      <ModelHealthHeader
        stats={h.stats}
        onFlush={h.handleFlush}
        onClearRequest={() => setShowClearConfirm(true)}
      />

      <ModelHealthFilters
        providers={h.providers}
        providerEndpoints={h.providerEndpoints}
        providerFilter={h.providerFilter}
        setProviderFilter={h.setProviderFilter}
        searchText={h.searchText}
        setSearchText={h.setSearchText}
        sourceFilter={h.sourceFilter}
        setSourceFilter={h.setSourceFilter}
        showExcluded={h.showExcluded}
        setShowExcluded={h.setShowExcluded}
        excludedCount={h.excludedModels.size}
        sortKey={h.sortKey}
        setSortKey={h.setSortKey}
        setSortDir={h.setSortDir}
      />

      <ModelHealthStats
        totalModels={h.totalModels}
        overallSuccessRate={h.overallSuccessRate}
        avgLatency={h.avgLatency}
        totalInferences={h.totalInferences}
      />

      <ModelHealthTable
        loading={h.loading}
        rows={h.rows}
        filtered={h.filtered}
        sortKey={h.sortKey}
        sortDir={h.sortDir}
        toggleSort={h.toggleSort}
      />

      <ConfirmModal
        open={showClearConfirm}
        title="Clear Model Health Data"
        message="This will delete all health traces, timeseries, and histogram data. This cannot be undone."
        confirmLabel="Clear All"
        danger
        onConfirm={() => {
          h.handleClear();
          setShowClearConfirm(false);
        }}
        onCancel={() => setShowClearConfirm(false)}
      />
    </div>
  );
}
