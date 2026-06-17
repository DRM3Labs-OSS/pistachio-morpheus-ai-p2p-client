/**
 * SessionDurationPicker — the duration/MOR-amount control inside the New
 * Session modal. Presets + slider in duration mode, a numeric input in MOR
 * mode. Pure presentation driven by the parent's stake state.
 */
import { useState } from "react";
import { SECONDS_PER_MOR, DURATION_PRESETS, formatDuration } from "./sessionStaking";

interface SessionDurationPickerProps {
  stakeAmount: string;
  setStakeAmount: (v: string) => void;
  availableMor: number;
}

export function SessionDurationPicker({
  stakeAmount,
  setStakeAmount,
  availableMor,
}: SessionDurationPickerProps) {
  const [durationMode, setDurationMode] = useState(true);
  const stakeNum = parseFloat(stakeAmount) || 0;
  const exceedsBalance = availableMor > 0 && stakeNum > availableMor;
  const presets = DURATION_PRESETS;
  const maxSeconds =
    availableMor > 0 ? Math.floor(availableMor * SECONDS_PER_MOR) : 604800;
  const maxMor = availableMor > 0 ? availableMor : 5000;
  const setFromDuration = (seconds: number) => {
    setStakeAmount(String(Math.max(2, Math.ceil(seconds / SECONDS_PER_MOR))));
  };

  return (
    <div className="space-y-4">
      <div className="flex items-center gap-2">
        <button
          onClick={() => setDurationMode(true)}
          className={`text-xs px-2.5 py-1 rounded-md transition-colors ${durationMode ? "bg-green-500/20 text-green-400 border border-green-500/50" : "text-stone-500 hover:text-stone-300 border border-transparent"}`}
        >
          Duration
        </button>
        <button
          onClick={() => setDurationMode(false)}
          className={`text-xs px-2.5 py-1 rounded-md transition-colors ${!durationMode ? "bg-green-500/20 text-green-400 border border-green-500/50" : "text-stone-500 hover:text-stone-300 border border-transparent"}`}
        >
          MOR amount
        </button>
      </div>

      {durationMode ? (
        <>
          <div className="flex flex-wrap gap-2">
            {presets.map((p) => {
              const morNeeded = Math.ceil(p.seconds / SECONDS_PER_MOR);
              const isActive = Math.abs(stakeNum - morNeeded) < 2;
              const canAfford = availableMor <= 0 || morNeeded <= availableMor;
              return (
                <button
                  key={p.label}
                  onClick={() => setFromDuration(p.seconds)}
                  disabled={!canAfford}
                  className={`px-3 py-1.5 text-sm border transition-colors ${
                    isActive
                      ? "bg-green-500/20 border-green-500 text-green-400"
                      : canAfford
                        ? "border-stone-600 text-stone-300 hover:border-stone-400"
                        : "border-stone-700/50 text-stone-600 cursor-not-allowed"
                  }`}
                >
                  <div className="font-medium text-xs">{p.label}</div>
                  <div className="text-[10px] opacity-60">{morNeeded} MOR</div>
                </button>
              );
            })}
            {availableMor > 0 && (
              <button
                onClick={() => setStakeAmount(String(Math.floor(availableMor)))}
                className="px-3 py-1.5 text-sm border border-stone-600 text-stone-300 hover:border-green-500 hover:text-green-400 transition-colors"
              >
                <div className="font-medium text-xs">Max</div>
                <div className="text-[10px] opacity-60">
                  {formatDuration(maxSeconds)}
                </div>
              </button>
            )}
          </div>
          <input
            type="range"
            min={2}
            max={Math.min(Math.floor(maxMor), 5000)}
            step={1}
            value={stakeNum || 100}
            onChange={(e) => setStakeAmount(e.target.value)}
            className="w-full h-1.5 bg-stone-700 appearance-none cursor-pointer accent-green-500"
          />
          <div className="flex justify-between text-[10px] text-stone-600">
            <span>2 MOR (~5m)</span>
            <span>
              {Math.min(Math.floor(maxMor), 5000)} MOR (~
              {formatDuration(
                Math.min(Math.floor(maxMor), 5000) * SECONDS_PER_MOR,
              )}
              )
            </span>
          </div>
        </>
      ) : (
        <div className="flex items-center gap-3">
          <input
            type="number"
            value={stakeAmount}
            onChange={(e) => setStakeAmount(e.target.value)}
            min="2"
            step="1"
            max={availableMor > 0 ? availableMor : undefined}
            className={`w-28 bg-stone-800 border px-3 py-2 text-white text-center font-medium focus:outline-none focus:ring-2 ${
              exceedsBalance
                ? "border-red-500 focus:ring-red-500"
                : "border-stone-600 focus:ring-green-500"
            }`}
          />
          <span className="text-[10px] uppercase tracking-wider text-stone-500">
            MOR
          </span>
        </div>
      )}

      {exceedsBalance && (
        <p className="text-xs text-red-400">
          Exceeds balance ({availableMor.toFixed(2)} MOR available)
        </p>
      )}
    </div>
  );
}
