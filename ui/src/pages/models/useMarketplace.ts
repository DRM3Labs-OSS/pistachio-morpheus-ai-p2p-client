import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { chatApi } from "../../api/client";
import { useDataStore, type ContextProbeResult } from "../../stores/dataStore";
import type { ModelSpec, SpeedTier } from "../../types";
import { isTestingPrice } from "../../stores/providerStore";
import { TEST_PROMPT, CONTEXT_PROBE_SIZES } from "./probeConstants";
import {
  generateContextProbePrompt,
  type MarketplaceBid,
  type MarketplaceProvider,
  type MarketplaceResponse,
} from "./marketplaceTypes";
import {
  buildCatalogByName,
  enrichProviderBids,
  filterEnrichedModels,
  computeStats,
  sortProviders,
} from "./marketplaceData";

export function useMarketplace() {
  const navigate = useNavigate();
  const {
    models: storeModels,
    loading: storeLoading,
    viewMode,
    sessionsHydrated,
  } = useDataStore();

  const [marketplace, setMarketplace] = useState<MarketplaceResponse | null>(
    null,
  );
  const [marketplaceLoading, setMarketplaceLoading] = useState(true);
  const [search, setSearch] = useState("");
  const [speedFilter, setSpeedFilter] = useState<SpeedTier | "all">("all");
  const [expandedProviders, setExpandedProviders] = useState<Set<string>>(
    new Set(),
  );

  const [testModel, setTestModel] = useState<ModelSpec | null>(null);
  const [testResult, setTestResult] = useState<{
    loading: boolean;
    response?: string;
    error?: string;
    latency?: number;
  }>({ loading: false });
  const [showStakeModal, setShowStakeModal] = useState(false);
  const [stakeModel, setStakeModel] = useState<ModelSpec | null>(null);
  const [showExcluded, setShowExcluded] = useState(false);
  const contextProbe = useDataStore((s) => s.contextProbe);
  const setContextProbe = useDataStore((s) => s.setContextProbe);

  useEffect(() => {
    const fetchMarketplace = async () => {
      try {
        const res = await fetch("/admin/api/marketplace");
        const json = await res.json();
        if (!json.error) {
          setMarketplace(json);
          const firstProd = json.providers?.find((p: MarketplaceProvider) =>
            p.bids.some(
              (b: MarketplaceBid) => !isTestingPrice(b.priceMorPerDay),
            ),
          );
          if (firstProd) {
            setExpandedProviders(
              new Set(
                json.providers
                  .filter((p: MarketplaceProvider) =>
                    p.bids.some(
                      (b: MarketplaceBid) => !isTestingPrice(b.priceMorPerDay),
                    ),
                  )
                  .map((p: MarketplaceProvider) => p.address),
              ),
            );
          }
        }
      } catch {
        // Fall back to catalog-only view
      }
      setMarketplaceLoading(false);
    };
    fetchMarketplace();
  }, []);

  const catalogByName = useMemo(
    () => buildCatalogByName(storeModels),
    [storeModels],
  );

  const enrichProvider = (provider: MarketplaceProvider) =>
    enrichProviderBids(provider, catalogByName);

  const filterModels = (models: ReturnType<typeof enrichProvider>) =>
    filterEnrichedModels(models, { showExcluded, search, speedFilter });

  const stats = useMemo(() => computeStats(marketplace), [marketplace]);

  const sortedProviders = useMemo(() => sortProviders(marketplace), [marketplace]);

  const runModelTest = async (model: ModelSpec) => {
    setTestModel(model);
    setTestResult({ loading: true });
    const start = Date.now();
    try {
      const result = await chatApi.send({
        model: model.id,
        messages: [{ role: "user", content: TEST_PROMPT }],
      });
      const latency = Date.now() - start;
      if (!result.ok)
        setTestResult({ loading: false, error: result.error, latency });
      else {
        const content =
          result.data?.choices?.[0]?.message?.content ?? "No response";
        setTestResult({ loading: false, response: content, latency });
      }
    } catch (err) {
      setTestResult({
        loading: false,
        error: err instanceof Error ? err.message : "Unknown error",
        latency: Date.now() - start,
      });
    }
  };

  const handleAutoStake = (model: ModelSpec) => {
    setStakeModel(model);
    setShowStakeModal(true);
  };

  const runContextProbe = async (model: ModelSpec) => {
    setContextProbe({
      running: true,
      modelId: model.id,
      currentSize: 0,
      results: [],
      maxVerified: 0,
    });
    const results: ContextProbeResult[] = [];
    let maxVerified = 0;
    const sizesToTest = CONTEXT_PROBE_SIZES.filter(
      (s) => s <= model.contextWindow,
    );

    for (const size of sizesToTest) {
      setContextProbe((prev) => ({ ...prev, currentSize: size }));
      const prompt = generateContextProbePrompt(size);
      const start = Date.now();
      try {
        const result = await chatApi.send({
          model: model.id,
          messages: [{ role: "user", content: prompt }],
          max_tokens: 1024,
        });
        const latencyMs = Date.now() - start;
        if (result.ok && result.data?.choices?.[0]?.message?.content) {
          results.push({ size, passed: true, latencyMs });
          maxVerified = size;
          setContextProbe((prev) => ({
            ...prev,
            results: [...results],
            maxVerified,
          }));
        } else {
          const errorMsg = result.error || "No response content";
          results.push({ size, passed: false, latencyMs, error: errorMsg });
          setContextProbe((prev) => ({ ...prev, results: [...results] }));
          const isHardFail =
            errorMsg.includes("no_session") ||
            errorMsg.includes("capacity") ||
            errorMsg.includes("no_open_lane");
          if (isHardFail) break;
        }
      } catch (err) {
        const latencyMs = Date.now() - start;
        const errorMsg = err instanceof Error ? err.message : "Unknown error";
        results.push({ size, passed: false, latencyMs, error: errorMsg });
        setContextProbe((prev) => ({ ...prev, results: [...results] }));
        const isHardFail =
          errorMsg.includes("no_session") ||
          errorMsg.includes("capacity") ||
          errorMsg.includes("no_open_lane");
        if (isHardFail) break;
      }
    }
    setContextProbe((prev) => ({ ...prev, running: false }));
  };

  const toggleProvider = (addr: string) => {
    setExpandedProviders((prev) => {
      const next = new Set(prev);
      if (next.has(addr)) next.delete(addr);
      else next.add(addr);
      return next;
    });
  };

  const expandAll = () => {
    if (!marketplace) return;
    setExpandedProviders(new Set(marketplace.providers.map((p) => p.address)));
  };

  const collapseAll = () => setExpandedProviders(new Set());

  return {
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
  };
}
