/** A single model-target row inside the PlanEditor. */
import { Dropdown } from "../Dropdown";
import type { PlanModelTarget } from "../../types";
import {
  estDuration,
  type DropdownOpt,
  type MarketProvider,
} from "./planEditorTypes";

interface Props {
  target: PlanModelTarget;
  idx: number;
  isFirst: boolean;
  isLast: boolean;
  provOpts: DropdownOpt[];
  marketProviders: MarketProvider[];
  updateTarget: (idx: number, updates: Partial<PlanModelTarget>) => void;
  removeTarget: (idx: number) => void;
  moveUp: (idx: number) => void;
  moveDown: (idx: number) => void;
}

export function TargetRow({
  target,
  idx,
  isFirst,
  isLast,
  provOpts,
  marketProviders,
  updateTarget,
  removeTarget,
  moveUp,
  moveDown,
}: Props) {
  return (
    <div className="flex flex-col gap-2 p-3 bg-stone-900/50 border border-stone-700 rounded-lg">
      <div className="flex items-center gap-3">
        {/* Priority */}
        <span className="text-xs text-stone-500 font-mono w-4 text-center">
          #{target.priority}
        </span>

        {/* Model name */}
        <div className="flex-1 min-w-0">
          <div className="text-sm text-white truncate">
            {target.displayName}
          </div>
          <div className="text-xs text-stone-500 font-mono truncate">
            {target.modelId}
          </div>
        </div>

        {/* Sessions */}
        <div className="w-20">
          <input
            type="number"
            min={1}
            max={20}
            value={target.targetSessions}
            onChange={(e) =>
              updateTarget(idx, {
                targetSessions: Math.max(1, parseInt(e.target.value) || 1),
              })
            }
            className="w-full px-2 py-1 bg-stone-700 border border-stone-600 rounded text-sm text-white text-center"
          />
          <div className="text-[10px] text-stone-500 text-center mt-0.5">
            sessions
          </div>
        </div>

        {/* MOR per session */}
        <div className="w-20">
          <input
            type="number"
            min={0.1}
            step={0.1}
            value={target.morPerSession}
            onChange={(e) =>
              updateTarget(idx, {
                morPerSession: Math.max(0.1, parseFloat(e.target.value) || 1),
              })
            }
            className="w-full px-2 py-1 bg-stone-700 border border-stone-600 rounded text-sm text-white text-center"
          />
          <div className="text-[10px] text-stone-500 text-center mt-0.5">
            MOR each
          </div>
        </div>

        {/* Estimated duration */}
        <div className="w-14 text-center">
          <div className="text-xs text-amber-400 font-mono">
            {estDuration(target.morPerSession)}
          </div>
          <div className="text-[10px] text-stone-500">est.</div>
        </div>

        {/* Priority up/down */}
        <div className="flex flex-col gap-0.5">
          <button
            onClick={() => moveUp(idx)}
            className="text-stone-500 hover:text-white text-xs px-1"
            disabled={isFirst}
          >
            ^
          </button>
          <button
            onClick={() => moveDown(idx)}
            className="text-stone-500 hover:text-white text-xs px-1"
            disabled={isLast}
          >
            v
          </button>
        </div>

        {/* Remove */}
        <button
          onClick={() => removeTarget(idx)}
          className="text-stone-500 hover:text-red-400 transition-colors p-1"
        >
          <svg
            className="w-4 h-4"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M6 18L18 6M6 6l12 12"
            />
          </svg>
        </button>
      </div>

      {/* Provider selection */}
      <div className="flex items-center gap-2 pl-7">
        <span className="text-[10px] text-stone-500 uppercase tracking-wider w-16 flex-shrink-0">
          Provider
        </span>
        <div className="flex-1 min-w-0">
          <Dropdown
            value={target.provider || ""}
            onChange={(v) => {
              if (v === "") {
                updateTarget(idx, {
                  provider: undefined,
                  providerEndpoint: undefined,
                });
              } else {
                const mp = marketProviders.find((p) => p.address === v);
                updateTarget(idx, {
                  provider: v,
                  providerEndpoint: mp?.endpoint || undefined,
                });
              }
            }}
            options={[{ value: "", label: "Auto (any provider)" }, ...provOpts]}
            placeholder="Auto (any provider)"
          />
        </div>
      </div>
    </div>
  );
}
