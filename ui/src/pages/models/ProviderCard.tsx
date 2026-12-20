import { Card } from "../../components/Card";
import type { ModelSpec } from "../../types";
import { isTestingPrice } from "../../stores/providerStore";
import type { EnrichedModel, MarketplaceProvider } from "./marketplaceTypes";
import { ProviderModelRow } from "./ProviderModelRow";

interface ProviderCardProps {
  provider: MarketplaceProvider;
  filtered: EnrichedModel[];
  isExpanded: boolean;
  sessionsHydrated: boolean;
  contextProbe: { running: boolean; modelId: string | null };
  onToggle: (addr: string) => void;
  onTestModel: (model: ModelSpec) => void;
  onContextProbe: (model: ModelSpec) => void;
}

export function ProviderCard({
  provider,
  filtered,
  isExpanded,
  sessionsHydrated,
  contextProbe,
  onToggle,
  onTestModel,
  onContextProbe,
}: ProviderCardProps) {
  const hasProd = provider.bids.some((b) => !isTestingPrice(b.priceMorPerDay));

  return (
    <Card
      className={`overflow-hidden transition-colors ${hasProd ? "border-stone-800/90 hover:border-stone-700/80" : "border-stone-800/60 opacity-60"}`}
    >
      <div className="px-3 sm:px-5 py-3 sm:py-3.5 flex items-center justify-between gap-2 hover:bg-stone-800/40 transition-colors overflow-hidden">
        <button
          onClick={() => onToggle(provider.address)}
          className="flex items-center gap-2 sm:gap-4 min-w-0 flex-1 text-left overflow-hidden"
        >
          <div
            className={`w-3 h-3 rounded-full shrink-0 ${hasProd ? "bg-green-500" : "bg-stone-600"}`}
          />
          <div className="min-w-0 overflow-hidden">
            <div className="flex items-center gap-2 sm:gap-3 flex-wrap">
              <a
                href={`https://basescan.org/address/${provider.address}`}
                target="_blank"
                rel="noopener noreferrer"
                className="font-mono text-white hover:text-cyan-400 font-medium text-sm sm:text-base transition-colors"
                onClick={(e) => e.stopPropagation()}
              >
                {provider.address.slice(0, 6)}...
                {provider.address.slice(-4)}
              </a>
              {provider.signed && (
                <span className="px-1.5 py-0.5 text-[10px] text-green-400/70 border border-green-500/20 rounded">
                  signed
                </span>
              )}
              <span className="hidden md:inline font-mono text-sm text-stone-500 break-all">
                {provider.endpoint || "no endpoint"}
              </span>
              {!hasProd && (
                <span className="px-1.5 py-0.5 text-stone-500 text-xs">
                  testing
                </span>
              )}
            </div>
          </div>
        </button>
        <div className="flex items-center gap-2 sm:gap-4 shrink-0">
          <div className="text-right">
            <span className="text-violet-400 font-bold">{filtered.length}</span>
            <span className="text-stone-500 text-xs sm:text-sm ml-1 hidden sm:inline">
              models
            </span>
          </div>
          <button onClick={() => onToggle(provider.address)}>
            <svg
              className={`w-5 h-5 text-stone-500 transition-transform ${isExpanded ? "rotate-180" : ""}`}
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={2}
                d="M19 9l-7 7-7-7"
              />
            </svg>
          </button>
        </div>
      </div>

      {isExpanded && filtered.length > 0 && (
        <div className="border-t border-stone-800/80 bg-stone-950/60 overflow-x-auto">
          <table className="w-full text-sm">
            <thead>
              <tr className="text-left text-stone-500 text-xs uppercase tracking-wide border-b border-stone-800">
                <th className="px-3 sm:px-5 py-3 font-medium">Sessions</th>
                <th className="px-3 sm:px-5 py-3 font-medium">Model</th>
                <th className="px-3 sm:px-5 py-3 font-medium text-right">
                  100 MOR
                </th>
                <th className="px-3 sm:px-5 py-3 font-medium">Context</th>
                <th className="px-3 sm:px-5 py-3 font-medium">Speed</th>
                <th className="px-3 sm:px-5 py-3 font-medium">Capabilities</th>
                <th className="px-3 sm:px-5 py-3 font-medium w-28">Actions</th>
              </tr>
            </thead>
            <tbody>
              {filtered
                .sort((a, b) => {
                  if (a.isTesting !== b.isTesting) return a.isTesting ? 1 : -1;
                  const aCat = a.catalog ? 1 : 0;
                  const bCat = b.catalog ? 1 : 0;
                  if (aCat !== bCat) return bCat - aCat;
                  const aLanes = a.catalog?.lanes ?? 0;
                  const bLanes = b.catalog?.lanes ?? 0;
                  if (bLanes !== aLanes) return bLanes - aLanes;
                  return a.bid.model.localeCompare(b.bid.model);
                })
                .map((enriched) => (
                  <ProviderModelRow
                    key={enriched.bid.model}
                    enriched={enriched}
                    sessionsHydrated={sessionsHydrated}
                    contextProbe={contextProbe}
                    onTestModel={onTestModel}
                    onContextProbe={onContextProbe}
                  />
                ))}
            </tbody>
          </table>
        </div>
      )}
    </Card>
  );
}
