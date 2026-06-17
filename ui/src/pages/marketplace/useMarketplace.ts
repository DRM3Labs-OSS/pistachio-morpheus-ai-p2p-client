import { useState, useEffect, useMemo } from "react";
import { isTestingPrice } from "../../stores/providerStore";
import type { Bid, Provider, MarketplaceData, DedupedBid } from "./types";

export function useMarketplace() {
  const [data, setData] = useState<MarketplaceData | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selectedModel, setSelectedModel] = useState<string>("");
  const [expandedProviders, setExpandedProviders] = useState<Set<string>>(
    new Set(),
  );

  useEffect(() => {
    const fetchData = async (retries = 3) => {
      setLoading(true);
      for (let i = 0; i < retries; i++) {
        try {
          const res = await fetch("/admin/api/marketplace");
          const json = await res.json();
          if (json.error) {
            if (i === retries - 1) setError(json.error);
            else {
              await new Promise((r) => setTimeout(r, 2000));
              continue;
            }
          } else {
            setData(json);
            setError(null);
            const firstActive = json.providers?.find((p: Provider) =>
              p.bids.some((b: Bid) => !isTestingPrice(b.priceMorPerDay)),
            );
            if (firstActive) {
              setExpandedProviders(new Set([firstActive.address]));
            }
            setLoading(false);
            return;
          }
        } catch (e) {
          if (i === retries - 1)
            setError(e instanceof Error ? e.message : "Failed to fetch");
          else {
            await new Promise((r) => setTimeout(r, 2000));
            continue;
          }
        }
      }
      setLoading(false);
    };
    fetchData();
  }, []);

  // Get all unique models across all providers
  const allModels = useMemo(() => {
    if (!data) return [];
    const models = new Set<string>();
    for (const provider of data.providers) {
      for (const bid of provider.bids) {
        models.add(bid.model);
      }
    }
    return Array.from(models).sort();
  }, [data]);

  // Model to provider count mapping
  const modelProviderCounts = useMemo(() => {
    if (!data) return new Map<string, number>();
    const counts = new Map<string, number>();
    for (const provider of data.providers) {
      const modelsFromThisProvider = new Set<string>();
      for (const bid of provider.bids) {
        modelsFromThisProvider.add(bid.model);
      }
      for (const model of modelsFromThisProvider) {
        counts.set(model, (counts.get(model) || 0) + 1);
      }
    }
    return counts;
  }, [data]);

  // Stats
  const stats = useMemo(() => {
    if (!data)
      return {
        providers: 0,
        activeProviders: 0,
        totalBids: 0,
        uniqueModels: 0,
        testingBids: 0,
      };
    let totalBids = 0;
    let testingBids = 0;
    const providersWithProductionBids = new Set<string>();

    for (const p of data.providers) {
      for (const bid of p.bids) {
        if (isTestingPrice(bid.priceMorPerDay)) {
          testingBids++;
        } else {
          totalBids++;
          providersWithProductionBids.add(p.address);
        }
      }
    }

    return {
      providers: data.providerCount,
      activeProviders: providersWithProductionBids.size,
      totalBids,
      testingBids,
      uniqueModels: allModels.length,
    };
  }, [data, allModels]);

  // Filter bids by selected model, dedupe, mark testing
  const filterAndDedupeBids = (bids: Bid[]): DedupedBid[] => {
    let filtered = bids;

    if (selectedModel) {
      filtered = filtered.filter((b) => b.model === selectedModel);
    }

    const seen = new Map<string, DedupedBid>();
    for (const bid of filtered) {
      const key = `${bid.model}|${bid.priceMorPerDay}`;
      if (seen.has(key)) {
        seen.get(key)!.bidCount++;
      } else {
        seen.set(key, {
          ...bid,
          bidCount: 1,
          isTesting: isTestingPrice(bid.priceMorPerDay),
        });
      }
    }
    return Array.from(seen.values());
  };

  const hasProductionBids = (provider: Provider) => {
    return provider.bids.some((b) => !isTestingPrice(b.priceMorPerDay));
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
    if (!data) return;
    setExpandedProviders(new Set(data.providers.map((p) => p.address)));
  };

  const collapseAll = () => {
    setExpandedProviders(new Set());
  };

  // Count production providers
  const productionProviders = useMemo(() => {
    if (!data) return [];
    return data.providers.filter((p) => hasProductionBids(p));
  }, [data]);

  return {
    data,
    loading,
    error,
    selectedModel,
    setSelectedModel,
    expandedProviders,
    allModels,
    modelProviderCounts,
    stats,
    filterAndDedupeBids,
    hasProductionBids,
    toggleProvider,
    expandAll,
    collapseAll,
    productionProviders,
  };
}
