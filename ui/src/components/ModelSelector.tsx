import { useState, useRef, useEffect } from "react";
import type { ModelSpec } from "../types";
import { StakeBadge, ContextBadge } from "./modelSelector/badges";
import { useModelStakeInfo } from "./modelSelector/useModelStakeInfo";
import { ModelDropdown } from "./modelSelector/ModelDropdown";

interface ModelSelectorProps {
  models: ModelSpec[];
  selectedModel: string;
  onSelect: (modelId: string) => void;
  onQuickStake?: (model: ModelSpec) => void;
  disabled?: boolean;
  inline?: boolean;
}

export function ModelSelector({
  models,
  selectedModel,
  onSelect,
  onQuickStake,
  disabled,
  inline,
}: ModelSelectorProps) {
  const [isOpen, setIsOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  const info = useModelStakeInfo();
  const { getStakeCount, getLiveCount, isModelBlocked } = info;

  const selectedModelData = models.find((m) => m.id === selectedModel);
  const displayName =
    selectedModelData?.displayName || selectedModel || "Select Model";
  const selectedLanes = selectedModelData
    ? getStakeCount(selectedModelData)
    : 0;
  const selectedLive = selectedModelData ? getLiveCount(selectedModelData) : 0;
  const selectedContext =
    selectedModelData?.contextWindow ?? selectedModelData?.context_length ?? 0;
  const selectedBlocked = selectedModelData
    ? isModelBlocked(selectedModelData)
    : false;

  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (
        containerRef.current &&
        !containerRef.current.contains(event.target as Node)
      ) {
        setIsOpen(false);
      }
    }
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  const handleSelect = (modelId: string) => {
    onSelect(modelId);
    setIsOpen(false);
  };

  const handleQuickStake = onQuickStake
    ? (model: ModelSpec) => {
        setIsOpen(false);
        onQuickStake(model);
      }
    : undefined;

  return (
    <div ref={containerRef} className="relative">
      {/* Dropdown Menu - Opens Upward */}
      {isOpen && (
        <ModelDropdown
          models={models}
          selectedModel={selectedModel}
          onSelect={handleSelect}
          onQuickStake={handleQuickStake}
          info={info}
        />
      )}

      {/* Trigger Button */}
      {inline ? (
        <button
          onClick={() => !disabled && setIsOpen(!isOpen)}
          disabled={disabled}
          className={`inline-flex items-center gap-2 text-xs transition-colors ${
            disabled
              ? "text-stone-500 cursor-not-allowed"
              : selectedBlocked
                ? "text-orange-400 hover:text-orange-300"
                : "text-stone-400 hover:text-white"
          }`}
        >
          <span
            className={
              selectedBlocked ? "text-orange-400/70" : "text-stone-500"
            }
          >
            {displayName}
          </span>
          <StakeBadge
            lanes={selectedLanes}
            live={selectedLive}
            blocked={selectedBlocked}
          />
          {selectedContext > 0 && <ContextBadge context={selectedContext} />}
          <span
            className={`text-[10px] ${
              selectedBlocked
                ? "text-orange-400"
                : selectedLanes > 0
                  ? "text-green-400"
                  : "text-red-400"
            }`}
          >
            {isOpen ? "▲" : "▼"}
          </span>
        </button>
      ) : (
        <button
          onClick={() => !disabled && setIsOpen(!isOpen)}
          disabled={disabled}
          className={`flex items-center gap-2 px-3 py-2 rounded-lg border transition-colors ${
            disabled
              ? "bg-stone-800/50 border-stone-700/50 text-stone-500 cursor-not-allowed"
              : selectedBlocked
                ? "bg-orange-900/20 border-orange-500/30 text-orange-400 hover:border-orange-500/50"
                : "bg-stone-800 border-stone-700 text-white hover:border-stone-600 hover:bg-stone-700"
          }`}
        >
          <svg
            className={`w-4 h-4 ${selectedBlocked ? "text-orange-400" : "text-green-400"}`}
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"
            />
          </svg>
          <span
            className={`text-sm font-medium truncate max-w-[150px] ${selectedBlocked ? "text-orange-400/80" : ""}`}
          >
            {displayName}
          </span>
          <StakeBadge
            lanes={selectedLanes}
            live={selectedLive}
            blocked={selectedBlocked}
            size="md"
          />
          <svg
            className={`w-4 h-4 transition-transform ${isOpen ? "rotate-180" : ""} ${
              selectedBlocked
                ? "text-orange-400"
                : selectedLanes > 0
                  ? "text-green-400"
                  : "text-red-400"
            }`}
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M5 15l7-7 7 7"
            />
          </svg>
        </button>
      )}
    </div>
  );
}
