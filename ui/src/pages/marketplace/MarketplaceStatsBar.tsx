import { Dropdown } from "../../components/Dropdown";
import { CONTRACTS } from "./types";
import type { MarketplaceData, Provider } from "./types";

interface SoloBannerProps {
  provider: Provider;
}

export function SoloProviderBanner({ provider }: SoloBannerProps) {
  return (
    <div className="bg-green-900/15 border border-green-500/20 px-4 py-3 text-sm">
      <div className="flex items-center gap-3">
        <span className="w-2 h-2 rounded-full bg-green-500 shrink-0" />
        <span className="text-stone-400">Sole production provider:</span>
        <a
          href={`https://basescan.org/address/${provider.address}`}
          target="_blank"
          rel="noopener noreferrer"
          className="font-mono text-cyan-400 hover:text-cyan-300"
        >
          {provider.address.slice(0, 10)}...
          {provider.address.slice(-6)}
        </a>
      </div>
      {provider.endpoint && (
        <div className="font-mono text-stone-500 text-xs mt-1.5 ml-5 break-all">
          {provider.endpoint}
        </div>
      )}
    </div>
  );
}

interface StatsFilterProps {
  data: MarketplaceData | null;
  stats: {
    activeProviders: number;
    totalBids: number;
    testingBids: number;
    uniqueModels: number;
  };
  allModels: string[];
  modelProviderCounts: Map<string, number>;
  selectedModel: string;
  setSelectedModel: (v: string) => void;
  expandAll: () => void;
  collapseAll: () => void;
}

export function MarketplaceStatsBar({
  data,
  stats,
  allModels,
  modelProviderCounts,
  selectedModel,
  setSelectedModel,
  expandAll,
  collapseAll,
}: StatsFilterProps) {
  return (
    <div className="bg-stone-800/50 px-4 py-3 flex flex-wrap items-center gap-3 sm:gap-5">
      <div>
        <span className="text-green-400 font-bold text-lg">
          {stats.activeProviders}
        </span>
        <span className="text-stone-500 ml-1 text-sm">providers</span>
      </div>
      <div className="w-px h-6 bg-stone-700 hidden sm:block" />
      <div>
        <span className="text-blue-400 font-bold text-lg">
          {stats.totalBids}
        </span>
        <span className="text-stone-500 ml-1 text-sm">bids</span>
        {stats.testingBids > 0 && (
          <span className="text-stone-600 ml-1 text-sm">
            +{stats.testingBids} testing
          </span>
        )}
      </div>
      <div className="w-px h-6 bg-stone-700 hidden sm:block" />
      <div>
        <span className="text-violet-400 font-bold text-lg">
          {stats.uniqueModels}
        </span>
        <span className="text-stone-500 ml-1 text-sm">models</span>
      </div>
      {(data?.signedProviders ?? 0) > 0 && (
        <>
          <div className="w-px h-6 bg-stone-700 hidden sm:block" />
          <div className="flex items-center gap-1.5">
            <svg
              className="w-3.5 h-3.5 text-green-400/70"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={2}
                d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z"
              />
            </svg>
            <span className="text-green-400/70 font-bold text-lg">
              {data?.signedProviders}
            </span>
            <span className="text-stone-500 text-sm">signed</span>
          </div>
        </>
      )}

      <div className="flex-1" />

      <div className="flex items-center gap-2">
        <div className="min-w-[160px]">
          <Dropdown
            value={selectedModel}
            onChange={setSelectedModel}
            options={[
              { value: "", label: "All Models" },
              ...allModels.map((m) => ({
                value: m,
                label: `${m} (${modelProviderCounts.get(m) || 0})`,
              })),
            ]}
            searchable
          />
        </div>
        <button
          onClick={expandAll}
          className="text-xs text-stone-400 hover:text-white px-2 py-1 border border-stone-700 rounded"
        >
          Expand
        </button>
        <button
          onClick={collapseAll}
          className="text-xs text-stone-400 hover:text-white px-2 py-1 border border-stone-700 rounded"
        >
          Collapse
        </button>
      </div>
    </div>
  );
}

interface ProvenanceProps {
  data: MarketplaceData;
}

export function ProvenanceBar({ data }: ProvenanceProps) {
  if (!data.merkleRoot) return null;
  return (
    <div className="bg-stone-800/30 border border-stone-700/30 px-4 py-2 flex flex-wrap items-center gap-4 text-xs font-mono">
      <span className="text-stone-500">provenance</span>
      {(data.receiptCount ?? 0) > 0 && (
        <span>
          <span className="text-stone-500">receipts:</span>{" "}
          <span className="text-green-400/70">{data.receiptCount}</span>
        </span>
      )}
      <span className="inline-flex items-center gap-1">
        <span className="text-stone-500">merkle:</span>
        <span className="text-cyan-400/70">{data.merkleRoot.slice(0, 16)}...</span>
        <button
          className="text-stone-600 hover:text-stone-400"
          title="Copy merkle root"
          onClick={() => navigator.clipboard.writeText(data.merkleRoot!)}
        >
          <svg
            className="w-3 h-3"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <rect
              x="9"
              y="9"
              width="13"
              height="13"
              rx="2"
              ry="2"
              strokeWidth="2"
            />
            <path
              d="M5 15H4a2 2 0 01-2-2V4a2 2 0 012-2h9a2 2 0 012 2v1"
              strokeWidth="2"
            />
          </svg>
        </button>
      </span>
    </div>
  );
}

export { CONTRACTS };
