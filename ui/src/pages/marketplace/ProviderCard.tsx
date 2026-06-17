import { Card } from "../../components/Card";
import type { Provider, DedupedBid } from "./types";

interface Props {
  provider: Provider;
  dedupedBids: DedupedBid[];
  hasProd: boolean;
  isExpanded: boolean;
  selectedModel: string;
  modelProviderCounts: Map<string, number>;
  onToggle: (addr: string) => void;
}

export function ProviderCard({
  provider,
  dedupedBids,
  hasProd,
  isExpanded,
  selectedModel,
  modelProviderCounts,
  onToggle,
}: Props) {
  const uniqueModels = new Set(dedupedBids.map((b) => b.model)).size;

  return (
    <Card
      className={`overflow-hidden ${
        hasProd ? "border-stone-700" : "border-stone-800 opacity-60"
      }`}
    >
      {/* Provider Header */}
      <div className="px-3 sm:px-5 py-3 sm:py-4 flex items-center justify-between gap-2 hover:bg-stone-800/50 transition-colors overflow-hidden">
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
                <span
                  className="px-1.5 py-0.5 text-[10px] text-green-400/70 border border-green-500/20 rounded"
                  title="Provenance signed by DRM3 explorer"
                >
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
            <span className="text-white font-bold">{dedupedBids.length}</span>
            <span className="text-stone-500 text-xs sm:text-sm ml-1 hidden sm:inline">
              bids
            </span>
          </div>
          <div className="text-right">
            <span className="text-violet-400 font-bold">{uniqueModels}</span>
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

      {/* Expanded Bids Table */}
      {isExpanded && dedupedBids.length > 0 && (
        <div className="border-t border-stone-700 bg-stone-900/50 overflow-x-auto">
          <table className="w-full text-sm">
            <thead>
              <tr className="text-left text-stone-500 text-xs uppercase tracking-wide border-b border-stone-800">
                <th className="px-3 sm:px-5 py-3 font-medium">Model</th>
                <th className="px-3 sm:px-5 py-3 font-medium text-right">
                  100 MOR =
                </th>
                <th className="px-3 sm:px-5 py-3 font-medium text-right">
                  Availability
                </th>
              </tr>
            </thead>
            <tbody>
              {dedupedBids
                .sort((a, b) => {
                  if (a.isTesting !== b.isTesting) return a.isTesting ? 1 : -1;
                  return a.model.localeCompare(b.model);
                })
                .map((bid) => {
                  const providerCount = modelProviderCounts.get(bid.model) || 1;
                  const otherProviders = providerCount - 1;
                  return (
                    <tr
                      key={`${bid.model}-${bid.priceMorPerDay}`}
                      className={`border-t border-stone-800/50 hover:bg-stone-800/30 ${bid.isTesting ? "opacity-40" : ""}`}
                    >
                      <td className="px-3 sm:px-5 py-3 text-white font-medium truncate max-w-[150px] sm:max-w-none">
                        {bid.model}
                        {bid.bidCount && bid.bidCount > 1 && (
                          <span className="ml-2 text-xs text-stone-500">
                            ({bid.bidCount} bids)
                          </span>
                        )}
                      </td>
                      <td className="px-3 sm:px-5 py-3 text-right font-mono text-stone-300">
                        {bid.durationFor100Mor || bid.daysFor10Mor}
                      </td>
                      <td className="px-3 sm:px-5 py-3 text-right">
                        {otherProviders > 0 ? (
                          <span className="text-violet-400 text-sm">
                            {otherProviders + 1} providers
                          </span>
                        ) : (
                          <span className="text-stone-500 text-sm">
                            1 provider
                          </span>
                        )}
                      </td>
                    </tr>
                  );
                })}
            </tbody>
          </table>
        </div>
      )}

      {isExpanded && dedupedBids.length === 0 && (
        <div className="border-t border-stone-700 bg-stone-900/50 px-5 py-4 text-stone-500 text-sm">
          {selectedModel ? `No bids for ${selectedModel}` : "No visible bids"}
        </div>
      )}
    </Card>
  );
}
