import { useState } from "react";
import type { ModelSpec } from "../../types";
import { ContextBadge } from "./badges";
import type { ModelStakeInfo } from "./useModelStakeInfo";

const HIDE_UNAVAILABLE_KEY = "pistachio_chat_hide_unavailable";

function readInitialHideUnavailable(): boolean {
  try {
    const saved = window.localStorage.getItem(HIDE_UNAVAILABLE_KEY);
    if (saved === "false") return false;
    return true; // Default: show only available models at the top
  } catch {
    return true;
  }
}

interface ModelDropdownProps {
  models: ModelSpec[];
  selectedModel: string;
  onSelect: (modelId: string) => void;
  onQuickStake?: (model: ModelSpec) => void;
  info: ModelStakeInfo;
}

export function ModelDropdown({
  models,
  selectedModel,
  onSelect,
  onQuickStake,
  info,
}: ModelDropdownProps) {
  const [hideUnavailable, setHideUnavailable] = useState<boolean>(
    readInitialHideUnavailable,
  );
  const { getStakeCount, getLiveCount, getCooldown, isModelBlocked } = info;

  const toggleHideUnavailable = () => {
    setHideUnavailable((prev) => {
      const next = !prev;
      try {
        window.localStorage.setItem(HIDE_UNAVAILABLE_KEY, String(next));
      } catch {
        // ignore storage failures in restricted contexts
      }
      return next;
    });
  };

  // Drop catalog entries with no display name / id — those render as a
  // blank row with a "0K" context badge and confuse the user. A model
  // with no name cannot be picked anyway.
  const valid = models.filter((m) => {
    const name = (m.displayName || "").trim();
    return name && name !== "Unknown" && m.id;
  });
  const sorted = [...valid].sort((a, b) => {
    const aExcluded = a.excluded ? 1 : 0;
    const bExcluded = b.excluded ? 1 : 0;
    if (aExcluded !== bExcluded) return aExcluded - bExcluded;
    const aStaked = getStakeCount(a);
    const bStaked = getStakeCount(b);
    const aBlocked = isModelBlocked(a);
    const bBlocked = isModelBlocked(b);
    if (aBlocked && !bBlocked) return 1;
    if (!aBlocked && bBlocked) return -1;
    if (aStaked > 0 && bStaked === 0) return -1;
    if (aStaked === 0 && bStaked > 0) return 1;
    if (aStaked !== bStaked) return bStaked - aStaked;
    return (a.displayName || a.id || "").localeCompare(
      b.displayName || b.id || "",
    );
  });
  // A model is "syncing" if it has live lanes but none usable yet AND at
  // least one is within its post-stake cooldown window (vs plain "unstaked").
  const isSyncing = (m: ModelSpec) =>
    !isModelBlocked(m) &&
    getStakeCount(m) === 0 &&
    getLiveCount(m) > 0 &&
    getCooldown(m) > 0;
  const stakedModels = sorted.filter(
    (m) => getStakeCount(m) > 0 && !isModelBlocked(m),
  );
  const syncingModels = sorted.filter(isSyncing);
  // 2026-04-28: Hide "Pending model lookup..." ghost entries entirely.
  // These are sessions with unresolved model IDs that clutter the dropdown.
  const blockedModels = sorted.filter(
    (m) =>
      isModelBlocked(m) &&
      !m.displayName?.includes("Pending") &&
      m.displayName !== "unknown",
  );
  const unstakedModels = sorted.filter(
    (m) => getStakeCount(m) === 0 && !isModelBlocked(m) && !isSyncing(m),
  );
  const unavailableCount = blockedModels.length + unstakedModels.length;

  const renderModel = (model: ModelSpec) => {
    const sessions = getStakeCount(model);
    const context = model.contextWindow ?? model.context_length ?? 0;
    const isSelected = model.id === selectedModel;
    const blocked = isModelBlocked(model);
    const isExcluded = model.excluded === true;
    const isUnstaked = sessions === 0 && !blocked && !isExcluded;
    const disabled = blocked || isExcluded || (isUnstaked && !onQuickStake);
    const handleClick = () => {
      if (disabled) return;
      if (isUnstaked && onQuickStake) {
        onQuickStake(model);
        return;
      }
      onSelect(model.id);
    };
    return (
      <button
        key={model.id}
        type="button"
        onClick={handleClick}
        disabled={disabled}
        className={`w-full text-left px-4 py-3 transition-all ${
          isExcluded
            ? "opacity-40 cursor-not-allowed border-l-2 border-l-red-500/30 border-y border-r border-y-transparent border-r-transparent"
            : blocked
              ? "opacity-30 cursor-not-allowed bg-orange-500/5 border-l-2 border-l-orange-500/50 border-y border-r border-y-transparent border-r-transparent"
              : isSelected
                ? "bg-green-600/10 border-l-2 border-l-green-500 border-y border-r border-y-transparent border-r-transparent"
                : sessions > 0
                  ? "hover:bg-stone-700/50 border-l-2 border-l-transparent hover:border-l-green-500/30 border-y border-r border-y-transparent border-r-transparent"
                  : "hover:bg-stone-800/70 border-l-2 border-l-transparent hover:border-l-stone-500 border-y border-r border-y-transparent border-r-transparent opacity-75 hover:opacity-100"
        }`}
      >
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2 min-w-0">
            <span
              className={`w-2 h-2 rounded-full flex-shrink-0 ${
                isExcluded
                  ? "bg-red-500/50"
                  : blocked
                    ? "bg-orange-500"
                    : sessions > 0
                      ? "bg-green-500"
                      : "bg-stone-600"
              }`}
            />
            <span
              className={`font-medium truncate ${
                isExcluded
                  ? "text-stone-500 line-through"
                  : blocked
                    ? "text-orange-400/70"
                    : isSelected
                      ? "text-green-400"
                      : "text-white"
              }`}
            >
              {model.displayName}
            </span>
          </div>
          <div className="flex items-center gap-2 flex-shrink-0">
            {sessions > 0 && !isExcluded && (
              <span className="text-[11px] font-mono text-green-400/80">
                {sessions}x
              </span>
            )}
            {isUnstaked && onQuickStake && (
              <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-green-500/15 border border-green-500/35 text-green-400">
                Stake →
              </span>
            )}
            {!isExcluded && <ContextBadge context={context} />}
            {isSelected && !disabled && !isUnstaked && (
              <svg
                className="w-4 h-4 text-green-400"
                fill="currentColor"
                viewBox="0 0 20 20"
              >
                <path
                  fillRule="evenodd"
                  d="M16.707 5.293a1 1 0 010 1.414l-8 8a1 1 0 01-1.414 0l-4-4a1 1 0 011.414-1.414L8 12.586l7.293-7.293a1 1 0 011.414 0z"
                  clipRule="evenodd"
                />
              </svg>
            )}
            {isExcluded && (
              <span className="text-[10px] text-red-400/60">excluded</span>
            )}
          </div>
        </div>
        <div className="flex items-center gap-2 mt-1 ml-4">
          {model.family && model.family !== "unknown" && (
            <span className="text-[10px] text-stone-500">{model.family}</span>
          )}
          {model.params_b && (
            <span className="text-[10px] text-stone-500">{model.params_b}B</span>
          )}
          {isUnstaked && onQuickStake && (
            <span className="text-[10px] text-stone-400">
              click to stake a lane
            </span>
          )}
          {blocked && !isExcluded && (
            <span className="text-[10px] text-orange-400/70">
              provider offline, not selectable
            </span>
          )}
        </div>
      </button>
    );
  };

  return (
    <div className="absolute bottom-full left-0 mb-2 w-96 max-h-[min(22rem,55vh)] overflow-y-auto bg-stone-900 border border-stone-600 rounded-[3px] shadow-2xl z-50 backdrop-blur-sm">
      {/* Header + Hide Unavailable Toggle */}
      <div className="sticky top-0 z-10 bg-stone-900 border-b border-stone-700 px-4 py-2 flex items-center justify-between gap-2">
        <span className="text-xs text-stone-400 uppercase tracking-wider">
          Available Models ({stakedModels.length})
        </span>
        {unavailableCount > 0 && (
          <label className="inline-flex items-center gap-1.5 text-[11px] text-stone-400 hover:text-stone-200 cursor-pointer select-none">
            <input
              type="checkbox"
              checked={hideUnavailable}
              onChange={toggleHideUnavailable}
              className="rounded border-stone-600 bg-stone-800 text-green-500 focus:ring-green-500/30 cursor-pointer"
            />
            <span>Hide unavailable</span>
          </label>
        )}
      </div>

      {/* Active sessions (always at top) */}
      {stakedModels.length > 0 ? (
        <div>
          <div className="px-4 pt-3 pb-1">
            <span className="text-[10px] text-green-400/70 uppercase tracking-widest font-semibold">
              Ready to Chat
            </span>
          </div>
          {stakedModels.map(renderModel)}
        </div>
      ) : (
        syncingModels.length === 0 && (
          <div className="px-4 py-4 text-xs text-stone-400">
            No staked models ready yet.{" "}
            {unavailableCount > 0 && hideUnavailable && (
              <button
                type="button"
                onClick={toggleHideUnavailable}
                className="text-green-400 hover:underline font-medium"
              >
                Show {unavailableCount} unavailable to stake →
              </button>
            )}
          </div>
        )
      )}

      {/* Syncing (freshly staked, in post-stake cooldown) */}
      {syncingModels.length > 0 && (
        <div>
          <div className="px-4 pt-3 pb-1 border-t border-stone-800">
            <span className="text-[10px] text-cyan-400/70 uppercase tracking-widest font-semibold">
              Syncing With Provider
            </span>
          </div>
          {syncingModels.map((model) => {
            const cooldown = getCooldown(model);
            const context = model.contextWindow ?? model.context_length ?? 0;
            return (
              <button
                key={model.id}
                type="button"
                disabled
                className="w-full text-left px-4 py-3 transition-all opacity-60 cursor-wait bg-cyan-500/5 border-l-2 border-l-cyan-500/50 border-y border-r border-y-transparent border-r-transparent"
                title={`Session just opened on chain. Waiting on provider sync (~${cooldown}s)`}
              >
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="w-2 h-2 rounded-full bg-cyan-400 animate-pulse flex-shrink-0" />
                    <span className="font-medium truncate text-cyan-200">
                      {model.displayName}
                    </span>
                  </div>
                  <div className="flex items-center gap-2 flex-shrink-0">
                    <span className="text-[11px] font-mono text-cyan-300/80">
                      ~{cooldown}s
                    </span>
                    <ContextBadge context={context} />
                  </div>
                </div>
                <div className="flex items-center gap-2 mt-1 ml-4">
                  <span className="text-[10px] text-cyan-400/70">
                    session syncing with provider. Usable in ~{cooldown}s
                  </span>
                </div>
              </button>
            );
          })}
        </div>
      )}

      {/* Unavailable section (hidden by default; shown only as a shortcut to stake) */}
      {!hideUnavailable && blockedModels.length > 0 && (
        <div>
          <div className="px-4 pt-3 pb-1 border-t border-stone-800">
            <span className="text-[10px] text-orange-400/60 uppercase tracking-widest font-semibold">
              Provider Offline ({blockedModels.length})
            </span>
          </div>
          {blockedModels.map(renderModel)}
        </div>
      )}

      {!hideUnavailable && unstakedModels.length > 0 && (
        <div>
          <div className="px-4 pt-3 pb-1 border-t border-stone-800 flex items-center justify-between">
            <span className="text-[10px] text-stone-500 uppercase tracking-widest font-semibold">
              Unavailable — Click to Stake ({unstakedModels.length})
            </span>
          </div>
          {unstakedModels.map(renderModel)}
        </div>
      )}

      {hideUnavailable && unavailableCount > 0 && (
        <div className="border-t border-stone-800 px-4 py-2 bg-stone-950/50">
          <button
            type="button"
            onClick={toggleHideUnavailable}
            className="text-[11px] text-stone-400 hover:text-green-400 transition-colors"
          >
            + Show {unavailableCount} unavailable models to quick-stake
          </button>
        </div>
      )}
    </div>
  );
}
