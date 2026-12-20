import { Input } from "../../components/Input";
import { Dropdown } from "../../components/Dropdown";
import type { Capability, SpeedTier } from "../../types";
import { capabilityLabels, capabilityIcons } from "./ModelIcons";

interface ModelFiltersProps {
  search: string;
  onSearchChange: (value: string) => void;
  speedFilter: SpeedTier | "all";
  onSpeedFilterChange: (value: SpeedTier | "all") => void;
  showExcluded: boolean;
  onToggleExcluded: () => void;
  onExpandAll: () => void;
  onCollapseAll: () => void;
}

export function ModelFilters({
  search,
  onSearchChange,
  speedFilter,
  onSpeedFilterChange,
  showExcluded,
  onToggleExcluded,
  onExpandAll,
  onCollapseAll,
}: ModelFiltersProps) {
  return (
    <div className="rounded-lg border border-stone-800/80 bg-stone-900/60 px-4 py-3 flex flex-wrap items-center gap-3 sm:gap-4 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)]">
      <div className="w-full sm:w-64">
        <Input
          placeholder="Search models..."
          value={search}
          onChange={(e) => onSearchChange(e.target.value)}
        />
      </div>
      <div className="w-full sm:w-36">
        <Dropdown
          value={speedFilter}
          onChange={(v) => onSpeedFilterChange(v as SpeedTier | "all")}
          options={[
            { value: "all", label: "All Speeds" },
            { value: "fast", label: "Fast" },
            { value: "balanced", label: "Balanced" },
            { value: "quality", label: "Quality" },
          ]}
        />
      </div>
      <div className="flex-1" />
      <div className="flex items-center gap-2">
        <button
          onClick={onToggleExcluded}
          className={`text-xs px-2 py-1 border rounded transition-colors ${!showExcluded ? "border-amber-500/50 text-amber-400 bg-amber-500/10" : "border-stone-700 text-stone-400 hover:text-white"}`}
        >
          {showExcluded ? "Hide Blacklisted" : "Show All"}
        </button>
        <button
          onClick={onExpandAll}
          className="text-xs text-stone-400 hover:text-white px-2 py-1 border border-stone-700 rounded"
        >
          Expand
        </button>
        <button
          onClick={onCollapseAll}
          className="text-xs text-stone-400 hover:text-white px-2 py-1 border border-stone-700 rounded"
        >
          Collapse
        </button>
      </div>
      <div className="w-full flex flex-wrap gap-3 mt-2 pt-2 border-t border-stone-700/50">
        {(Object.keys(capabilityIcons) as Capability[]).map((cap) => (
          <div
            key={cap}
            className="flex items-center gap-1 text-stone-500 text-xs"
          >
            <span className="text-stone-400">{capabilityIcons[cap]}</span>
            {capabilityLabels[cap]}
          </div>
        ))}
      </div>
    </div>
  );
}
