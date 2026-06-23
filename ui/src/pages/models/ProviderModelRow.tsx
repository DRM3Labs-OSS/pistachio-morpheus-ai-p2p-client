import { Tag } from "../../components/Tag";
import type { ModelSpec } from "../../types";
import {
  capabilityLabels,
  capabilityIcons,
  displayableCapabilities,
} from "./ModelIcons";
import type { EnrichedModel } from "./marketplaceTypes";

interface ProviderModelRowProps {
  enriched: EnrichedModel;
  sessionsHydrated: boolean;
  contextProbe: { running: boolean; modelId: string | null };
  onTestModel: (model: ModelSpec) => void;
  onContextProbe: (model: ModelSpec) => void;
}

export function ProviderModelRow({
  enriched,
  sessionsHydrated,
  contextProbe,
  onTestModel,
  onContextProbe,
}: ProviderModelRowProps) {
  const cat = enriched.catalog;
  const lanes = cat?.lanes ?? 0;
  const isExcluded = cat?.excluded === true;
  const contextK = cat?.contextWindow
    ? (cat.contextWindow / 1000).toFixed(0) + "K"
    : null;
  const caps = displayableCapabilities(cat?.capabilities);

  return (
    <tr
      className={`border-t border-stone-800/50 hover:bg-stone-800/30 ${enriched.isTesting ? "opacity-40" : ""} ${isExcluded ? "opacity-40" : ""}`}
    >
      <td className="px-3 sm:px-5 py-3 text-center">
        <span
          className={`font-bold text-lg ${lanes > 0 ? "text-green-400" : "text-stone-600"}`}
        >
          {lanes}
        </span>
      </td>
      <td className="px-3 sm:px-5 py-3">
        <p
          className={`font-medium ${isExcluded ? "text-stone-500 line-through" : "text-white"}`}
        >
          {cat?.displayName || enriched.bid.model}
        </p>
      </td>
      <td className="px-3 sm:px-5 py-3 text-right font-mono text-stone-400 text-xs">
        {enriched.bid.durationFor100Mor || enriched.bid.daysFor10Mor || "-"}
      </td>
      <td className="px-3 sm:px-5 py-3">
        {contextK ? (
          <span className="text-white">{contextK}</span>
        ) : (
          <span className="text-stone-600">-</span>
        )}
      </td>
      <td className="px-3 sm:px-5 py-3">
        {cat?.speedTier ? (
          <Tag variant="outline">{cat.speedTier}</Tag>
        ) : (
          <span className="text-stone-600">-</span>
        )}
      </td>
      <td className="px-3 sm:px-5 py-3">
        {caps.length === 0 ? (
          <span className="text-stone-600 text-xs">-</span>
        ) : (
          <div
            className="flex flex-wrap gap-1.5"
            title={caps.map((c) => capabilityLabels[c]).join(", ")}
          >
            {caps.map((cap) => (
              <span
                key={cap}
                className="text-stone-400 hover:text-white transition-colors"
                title={capabilityLabels[cap]}
              >
                {capabilityIcons[cap]}
              </span>
            ))}
          </div>
        )}
      </td>
      <td className="px-3 sm:px-5 py-3">
        <div className="flex flex-col gap-1">
          {(() => {
            if (!cat)
              return (
                <span className="text-xs text-stone-600 italic">
                  Not in catalog
                </span>
              );
            const hasSessions = lanes > 0;
            const providerDead = cat.providerBlocked === true;
            if (!hasSessions)
              return (
                <span className="text-xs text-stone-600 italic">
                  {sessionsHydrated ? "No session" : "Loading..."}
                </span>
              );
            if (providerDead)
              return (
                <span
                  className="text-xs text-orange-400/70 italic"
                  title="Provider offline"
                >
                  Provider offline
                </span>
              );
            if (isExcluded)
              return (
                <span className="text-xs text-red-400/60 italic">Excluded</span>
              );
            return (
              <>
                <button
                  onClick={() => onTestModel(cat)}
                  className="px-2.5 py-1.5 text-xs font-medium text-green-400 bg-green-400/10 hover:bg-green-400/20 rounded transition-colors border border-green-500/50 hover:border-green-400"
                >
                  Test
                </button>
                <button
                  onClick={() => onContextProbe(cat)}
                  disabled={contextProbe.running}
                  className={`px-2.5 py-1.5 text-xs font-medium rounded transition-colors border leading-tight ${contextProbe.running && contextProbe.modelId === cat.id ? "text-yellow-400 bg-yellow-400/10 border-yellow-400" : "text-blue-400 bg-blue-400/10 hover:bg-blue-400/20 border-blue-500/50 hover:border-blue-400"}`}
                >
                  <span className="block">Context</span>
                  <span className="block">Probe</span>
                </button>
              </>
            );
          })()}
        </div>
      </td>
    </tr>
  );
}
