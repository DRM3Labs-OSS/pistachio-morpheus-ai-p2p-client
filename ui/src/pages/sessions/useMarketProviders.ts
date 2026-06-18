/**
 * useMarketProviders — fetches marketplace providers from chain on mount,
 * auto-selects the provider with the most bids, and derives the unique,
 * sorted model list for the currently selected provider.
 */
import { useState, useEffect, useMemo } from "react";
import type { MarketProvider } from "./NewSessionModal";

export function useMarketProviders(
  selectedProvider: string,
  setSelectedProvider: (v: string) => void,
) {
  const [providers, setProviders] = useState<MarketProvider[]>([]);
  const [providersLoading, setProvidersLoading] = useState(true);

  useEffect(() => {
    const fetchProviders = async () => {
      try {
        const res = await fetch("/admin/api/marketplace");
        const data = await res.json();
        if (data.providers) {
          setProviders(data.providers);
          if (!selectedProvider && data.providers.length > 0) {
            const best = data.providers.reduce(
              (a: MarketProvider, b: MarketProvider) =>
                a.bids.length > b.bids.length ? a : b,
            );
            setSelectedProvider(best.address);
          }
        }
      } catch (e) {
        console.error("Failed to fetch providers:", e);
      } finally {
        setProvidersLoading(false);
      }
    };
    fetchProviders();
  }, []);

  const providerModels = useMemo(() => {
    if (!selectedProvider) return [];
    const provider = providers.find((p) => p.address === selectedProvider);
    if (!provider) return [];
    const seen = new Set<string>();
    return provider.bids
      .filter((b) => {
        if (seen.has(b.model)) return false;
        seen.add(b.model);
        return true;
      })
      .sort((a, b) => a.model.localeCompare(b.model));
  }, [selectedProvider, providers]);

  return { providers, providersLoading, providerModels };
}
