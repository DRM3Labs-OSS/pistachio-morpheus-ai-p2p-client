import { useState } from "react";
import { StyledSelect } from "../../components/StyledSelect";
import { shortAddress } from "./helpers";
import type { SourceFilter, SortKey } from "./types";

const sourcePills: { key: SourceFilter; label: string }[] = [
  { key: "all", label: "All" },
  { key: "chat", label: "Chat" },
];

interface Props {
  providers: string[];
  providerEndpoints: Record<string, string>;
  providerFilter: string;
  setProviderFilter: (v: string) => void;
  searchText: string;
  setSearchText: (v: string) => void;
  sourceFilter: SourceFilter;
  setSourceFilter: (v: SourceFilter) => void;
  showExcluded: boolean;
  setShowExcluded: (v: boolean) => void;
  excludedCount: number;
  sortKey: SortKey;
  setSortKey: (v: SortKey) => void;
  setSortDir: (v: "asc" | "desc") => void;
}

export function ModelHealthFilters({
  providers,
  providerEndpoints,
  providerFilter,
  setProviderFilter,
  searchText,
  setSearchText,
  sourceFilter,
  setSourceFilter,
  showExcluded,
  setShowExcluded,
  excludedCount,
  sortKey,
  setSortKey,
  setSortDir,
}: Props) {
  const [showProviderDropdown, setShowProviderDropdown] = useState(false);

  return (
    <div className="flex flex-wrap items-center gap-3">
      {/* Provider dropdown (styled) */}
      <div className="relative">
        <button
          onClick={() => setShowProviderDropdown((v) => !v)}
          className="bg-stone-800 border border-stone-700 text-stone-300 text-sm rounded px-3 py-1.5 focus:outline-none focus:border-stone-500 flex items-center gap-2 min-w-[180px] hover:border-stone-500 transition-colors"
        >
          <span className="truncate flex-1 text-left">
            {providerFilter === "all" ? (
              "All Providers"
            ) : (
              <>
                <span className="font-mono">{shortAddress(providerFilter)}</span>
                {providerEndpoints[providerFilter.toLowerCase()] && (
                  <span className="text-stone-500 ml-1">
                    {providerEndpoints[providerFilter.toLowerCase()]}
                  </span>
                )}
              </>
            )}
          </span>
          <svg
            className="w-3.5 h-3.5 text-stone-500 flex-shrink-0"
            viewBox="0 0 12 12"
            fill="currentColor"
          >
            <path d="M6 8l4-4H2z" />
          </svg>
        </button>
        {showProviderDropdown && (
          <>
            <div
              className="fixed inset-0 z-10"
              onClick={() => setShowProviderDropdown(false)}
            />
            <div className="absolute left-0 top-full mt-1 bg-stone-800 border border-stone-700 rounded shadow-xl z-20 min-w-[320px] max-h-72 overflow-y-auto">
              <button
                onClick={() => {
                  setProviderFilter("all");
                  setShowProviderDropdown(false);
                }}
                className={`w-full text-left px-3 py-2 text-sm transition-colors ${providerFilter === "all" ? "bg-stone-700 text-white" : "text-stone-300 hover:bg-stone-700/60"}`}
              >
                All Providers
              </button>
              {providers.map((p) => {
                const endpoint = providerEndpoints[p.toLowerCase()] || "";
                return (
                  <button
                    key={p}
                    onClick={() => {
                      setProviderFilter(p);
                      setShowProviderDropdown(false);
                    }}
                    className={`w-full text-left px-3 py-2 text-sm transition-colors border-t border-stone-700/50 ${providerFilter === p ? "bg-stone-700 text-white" : "text-stone-300 hover:bg-stone-700/60"}`}
                  >
                    <span className="font-mono text-xs">{shortAddress(p)}</span>
                    {endpoint && (
                      <span className="text-stone-500 text-xs ml-2">
                        {endpoint}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </>
        )}
      </div>

      {/* Model search */}
      <input
        type="text"
        placeholder="Search model name..."
        value={searchText}
        onChange={(e) => setSearchText(e.target.value)}
        className="bg-stone-800 border border-stone-700 text-stone-300 text-sm rounded px-3 py-1.5 w-56 focus:outline-none focus:border-stone-500 placeholder:text-stone-600"
      />

      {/* Source pills */}
      <div className="flex items-center gap-1">
        {sourcePills.map((pill) => (
          <button
            key={pill.key}
            onClick={() => setSourceFilter(pill.key)}
            className={`px-3 py-1 rounded text-xs font-medium transition-colors ${
              sourceFilter === pill.key
                ? "bg-stone-700 text-white border border-stone-500"
                : "text-stone-500 border border-stone-700 hover:text-stone-300 hover:border-stone-600"
            }`}
          >
            {pill.label}
          </button>
        ))}
      </div>

      {excludedCount > 0 && (
        <button
          onClick={() => setShowExcluded(!showExcluded)}
          className={`text-xs px-2.5 py-1.5 border rounded transition-colors ${showExcluded ? "border-red-500/50 text-red-400 bg-red-500/10" : "border-stone-700 text-stone-400 hover:text-white"}`}
        >
          {showExcluded ? "Hide Excluded" : `Show ${excludedCount} Excluded`}
        </button>
      )}

      {/* Sort dropdown */}
      <StyledSelect
        value={sortKey}
        onChange={(v) => {
          setSortKey(v as SortKey);
          setSortDir(["model", "provider"].includes(v) ? "asc" : "desc");
        }}
        options={[
          { value: "last_tested", label: "Last tested" },
          { value: "success_rate", label: "Success rate" },
          { value: "avg_latency", label: "Avg latency" },
          { value: "total_tests", label: "Total tests" },
          { value: "model", label: "Model name" },
          { value: "provider", label: "Provider" },
        ]}
        className="ml-auto"
      />
    </div>
  );
}
