import type { ModelSpec, SpeedTier } from "../../types";
import { isTestingPrice } from "../../stores/providerStore";
import type {
  EnrichedModel,
  MarketplaceProvider,
  MarketplaceResponse,
} from "./marketplaceTypes";

export function buildCatalogByName(
  storeModels: ModelSpec[],
): Map<string, ModelSpec> {
  const map = new Map<string, ModelSpec>();
  for (const m of storeModels) {
    map.set(m.id.toLowerCase(), m);
    if (m.displayName) map.set(m.displayName.toLowerCase(), m);
  }
  return map;
}

export function enrichProviderBids(
  provider: MarketplaceProvider,
  catalogByName: Map<string, ModelSpec>,
): EnrichedModel[] {
  const seen = new Map<string, EnrichedModel>();
  for (const bid of provider.bids) {
    const key = bid.model.toLowerCase();
    if (seen.has(key)) continue;
    const catalog = catalogByName.get(bid.model.toLowerCase());
    seen.set(key, {
      bid,
      catalog,
      isTesting: isTestingPrice(bid.priceMorPerDay),
    });
  }
  return Array.from(seen.values());
}

export function filterEnrichedModels(
  models: EnrichedModel[],
  opts: { showExcluded: boolean; search: string; speedFilter: SpeedTier | "all" },
): EnrichedModel[] {
  return models.filter((m) => {
    if (!opts.showExcluded && m.catalog?.excluded) return false;
    if (opts.search) {
      const s = opts.search.toLowerCase();
      const name = m.bid.model.toLowerCase();
      const display = (m.catalog?.displayName || "").toLowerCase();
      if (!name.includes(s) && !display.includes(s)) return false;
    }
    if (opts.speedFilter !== "all" && m.catalog?.speedTier !== opts.speedFilter)
      return false;
    return true;
  });
}

export function computeStats(marketplace: MarketplaceResponse | null) {
  if (!marketplace)
    return {
      providers: 0,
      productionProviders: 0,
      totalModels: 0,
      uniqueModels: 0,
    };
  const allModels = new Set<string>();
  let totalModels = 0;
  let productionProviders = 0;
  for (const p of marketplace.providers) {
    const hasProd = p.bids.some((b) => !isTestingPrice(b.priceMorPerDay));
    if (hasProd) productionProviders++;
    const providerModels = new Set<string>();
    for (const b of p.bids) {
      providerModels.add(b.model.toLowerCase());
      allModels.add(b.model.toLowerCase());
    }
    totalModels += providerModels.size;
  }
  return {
    providers: marketplace.providerCount,
    productionProviders,
    totalModels,
    uniqueModels: allModels.size,
  };
}

export function sortProviders(
  marketplace: MarketplaceResponse | null,
): MarketplaceProvider[] {
  if (!marketplace) return [];
  return [...marketplace.providers].sort((a, b) => {
    const aHasProd = a.bids.some((bid) => !isTestingPrice(bid.priceMorPerDay));
    const bHasProd = b.bids.some((bid) => !isTestingPrice(bid.priceMorPerDay));
    if (aHasProd !== bHasProd) return bHasProd ? 1 : -1;
    return b.bidCount - a.bidCount;
  });
}
