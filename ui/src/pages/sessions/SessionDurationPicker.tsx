/**
 * SessionDurationPicker — the duration/MOR-amount control inside the New
 * Session modal. Presets + slider in duration mode, a numeric input in MOR
 * mode. Pure presentation driven by the parent's stake state.
 */
import { useState } from "react";
import {
  DURATION_PRESETS,
  MIN_STAKE_MOR,
  formatDuration,
  formatStakeInput,
  secondsPerMorForPrice,
} from "./sessionStaking";

interface SessionDurationPickerProps {
  stakeAmount: string;
  setStakeAmount: (v: string) => void;
  availableMor: number;
  priceMorPerDay?: string;
}

export function SessionDurationPicker({
  stakeAmount,
  setStakeAmount,
  availableMor,
  priceMorPerDay,
}: SessionDurationPickerProps) {
  const [durationMode, setDurationMode] = useState(true);
  const secsPerMor = secondsPerMorForPrice(priceMorPerDay);
  const stakeNum = parseFloat(stakeAmount) || 0;
  const exceedsBalance = availableMor > 0 && stakeNum > availableMor;
  const presets = DURATION_PRESETS;
  const minMor = Math.max(MIN_STAKE_MOR, Math.ceil((300 / secsPerMor) * 100) / 100);
  const sliderMaxMor = Math.max(
    minMor * 2,
    Math.min(availableMor > 0 ? availableMor : 100, Math.ceil(604800 / secsPerMor)),
  );
  const sliderStep = sliderMaxMor <= 10 ? 0.05 : sliderMaxMor <= 100 ? 0.5 : 1;
  const maxSeconds =
    availableMor > 0 ? Math.floor(availableMor * secsPerMor) : 604800;
  const setFromDuration = (seconds: number) => {
    const needed = Math.max(MIN_STAKE_MOR, seconds / secsPerMor);
    setStakeAmount(formatStakeInput(needed));
  };

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          <button
            onClick={() => setDurationMode(true)}
            className={`text-xs px-2.5 py-1 rounded transition-colors ${durationMode ? "bg-green-500/15 text-green-400 border border-green-500/40" : "text-stone-400 hover:text-stone-200 border border-transparent"}`}
          >
            Duration
          </button>
          <button
            onClick={() => setDurationMode(false)}
            className={`text-xs px-2.5 py-1 rounded transition-colors ${!durationMode ? "bg-green-500/15 text-green-400 border border-green-500/40" : "text-stone-400 hover:text-stone-200 border border-transparent"}`}
          >
            MOR amount
          </button>
        </div>
        {priceMorPerDay && parseFloat(priceMorPerDay) > 0 && (
          <span className="text-[11px] font-mono text-stone-500">
            Bid: {parseFloat(priceMorPerDay).toFixed(4)} MOR/day
          </span>
        )}
      </div>

      {durationMode ? (
        <>
          <div className="flex flex-wrap gap-2">
            {presets.map((p) => {
              const morNeeded = Math.max(MIN_STAKE_MOR, p.seconds / secsPerMor);
              const morLabel = formatStakeInput(morNeeded);
              const isActive =
                stakeNum > 0 &&
                Math.abs(stakeNum - morNeeded) / Math.max(morNeeded, 0.1) < 0.08;
              const canAfford = availableMor <= 0 || morNeeded <= availableMor;
              return (
                <button
                  key={p.label}
                  onClick={() => setFromDuration(p.seconds)}
                  disabled={!canAfford}
                  className={`px-3 py-1.5 rounded text-sm border transition-colors ${
                    isActive
                      ? "bg-green-500/15 border-green-500/60 text-green-400"
                      : canAfford
                        ? "border-stone-700/90 bg-stone-950/50 text-stone-300 hover:border-stone-500"
                        : "border-stone-800 text-stone-600 cursor-not-allowed"
                  }`}
                >
                  <div className="font-medium text-xs">{p.label}</div>
                  <div className="text-[10px] font-mono opacity-75">
                    {morLabel} MOR
                  </div>
                </button>
              );
            })}
            {availableMor > MIN_STAKE_MOR && (
              <button
                onClick={() =>
                  setStakeAmount(
                    String(Math.floor(availableMor * 100) / 100),
                  )
                }
                className="px-3 py-1.5 rounded text-sm border border-stone-700/90 bg-stone-950/50 text-stone-300 hover:border-green-500/50 hover:text-green-400 transition-colors"
              >
                <div className="font-medium text-xs">Max</div>
                <div className="text-[10px] font-mono opacity-75">
                  {formatDuration(maxSeconds)}
                </div>
              </button>
            )}
          </div>
          <input
            type="range"
            min={MIN_STAKE_MOR}
            max={sliderMaxMor}
            step={sliderStep}
            value={Math.min(Math.max(stakeNum || minMor, MIN_STAKE_MOR), sliderMaxMor)}
            onChange={(e) => setStakeAmount(e.target.value)}
            className="w-full h-1.5 rounded bg-stone-800 appearance-none cursor-pointer accent-green-500"
          />
          <div className="flex justify-between text-[11px] font-mono text-stone-500">
            <span>{formatStakeInput(minMor)} MOR (~5m)</span>
            <span>
              {formatStakeInput(sliderMaxMor)} MOR (~
              {formatDuration(sliderMaxMor * secsPerMor)})
            </span>
          </div>
        </>
      ) : (
        <div className="flex items-center gap-3">
          <input
            type="number"
            value={stakeAmount}
            onChange={(e) => setStakeAmount(e.target.value)}
            min={MIN_STAKE_MOR}
            step="0.1"
            max={availableMor > 0 ? availableMor : undefined}
            className={`w-32 rounded bg-stone-950 border px-3 py-2 text-white text-center font-mono font-medium focus:outline-none focus:ring-1 ${
              exceedsBalance
                ? "border-red-500 focus:ring-red-500"
                : "border-stone-700 focus:border-green-500/60 focus:ring-green-500/40"
            }`}
          />
          <span className="text-xs uppercase tracking-wider text-stone-500">
            MOR
          </span>
        </div>
      )}

      {exceedsBalance && (
        <p className="text-xs text-red-400">
          Exceeds available balance ({availableMor.toFixed(4)} MOR available)
        </p>
      )}
    </div>
  );
}
