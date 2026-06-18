import { Button } from "../../components/Button";
import { Dropdown } from "../../components/Dropdown";
import {
  type MarketProvider,
  SECONDS_PER_MOR,
  formatDuration,
} from "./sessionStaking";
import { SessionDurationPicker } from "./SessionDurationPicker";

interface NewSessionModalProps {
  providers: MarketProvider[];
  providersLoading: boolean;
  selectedProvider: string;
  setSelectedProvider: (v: string) => void;
  selectedModel: string;
  setSelectedModel: (v: string) => void;
  stakeAmount: string;
  setStakeAmount: (v: string) => void;
  availableMor: number;
  creating: boolean;
  onClose: () => void;
  onCreate: () => void;
  providerModels: Array<{
    bidId: string;
    model: string;
    priceMorPerDay: string;
  }>;
}

export type { MarketProvider } from "./sessionStaking";

export function NewSessionModal({
  providers,
  providersLoading,
  selectedProvider,
  setSelectedProvider,
  selectedModel,
  setSelectedModel,
  stakeAmount,
  setStakeAmount,
  availableMor,
  creating,
  onClose,
  onCreate,
  providerModels,
}: NewSessionModalProps) {
  const stakeNum = parseFloat(stakeAmount) || 0;
  const exceedsBalance = availableMor > 0 && stakeNum > availableMor;
  const currentSeconds = stakeNum * SECONDS_PER_MOR;
  const durationColor = "text-white";

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="bg-stone-900 border border-stone-600 rounded-2xl shadow-2xl w-full max-w-lg mx-4 overflow-hidden">
        {/* Modal header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-stone-700">
          <div>
            <h2 className="text-lg font-semibold text-white">New Session</h2>
            <p className="text-xs text-stone-500 mt-0.5">
              Lock MOR as collateral — returned in full when session closes
            </p>
          </div>
          <button
            onClick={onClose}
            className="text-stone-500 hover:text-white transition-colors p-1 hover:bg-stone-800"
          >
            <svg className="w-5 h-5" fill="currentColor" viewBox="0 0 20 20">
              <path
                fillRule="evenodd"
                d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"
                clipRule="evenodd"
              />
            </svg>
          </button>
        </div>

        {/* Modal body */}
        <div className="px-6 py-5 space-y-5">
          {/* Provider */}
          <div className="space-y-1.5">
            <label className="text-xs text-stone-400 uppercase tracking-wider font-medium">
              Provider
            </label>
            <Dropdown
              value={selectedProvider}
              onChange={(v) => {
                setSelectedProvider(v);
                setSelectedModel("");
              }}
              options={[...providers]
                .filter((p) => p.bids.length > 0)
                .sort((a, b) => b.bids.length - a.bids.length)
                .map((p) => ({
                  value: p.address,
                  label: `${p.endpoint || p.address.slice(0, 10) + "..."}`,
                  description: `${p.bids.length} model${p.bids.length !== 1 ? "s" : ""}`,
                }))}
              placeholder={
                providersLoading ? "Loading providers..." : "Select provider..."
              }
            />
          </div>

          {/* Model */}
          {selectedProvider && (
            <div className="space-y-1.5">
              <label className="text-xs text-stone-400 uppercase tracking-wider font-medium">
                Model
              </label>
              <Dropdown
                value={selectedModel}
                onChange={setSelectedModel}
                options={providerModels.map((b) => ({
                  value: b.model,
                  label: b.model,
                  description: `~${Math.round((100 * 136) / 3600)} hr per 100 MOR`,
                }))}
                searchable
                placeholder="Select model..."
              />
            </div>
          )}

          {/* Duration */}
          {selectedModel && (
            <SessionDurationPicker
              stakeAmount={stakeAmount}
              setStakeAmount={setStakeAmount}
              availableMor={availableMor}
            />
          )}
        </div>

        {/* Modal footer */}
        {selectedModel && (
          <div className="px-6 py-4 border-t border-stone-700 bg-stone-800/50">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-5">
                <div>
                  <div className="text-[10px] text-stone-500 uppercase">
                    Duration
                  </div>
                  <div className={`text-lg font-bold ${durationColor}`}>
                    {stakeNum > 0 ? formatDuration(currentSeconds) : "--"}
                  </div>
                </div>
                <div className="h-8 w-px bg-stone-700" />
                <div>
                  <div className="text-[10px] text-stone-500 uppercase">
                    Lock
                  </div>
                  <div className="text-lg font-bold text-white">
                    {stakeNum > 0 ? `${stakeNum} MOR` : "--"}
                  </div>
                </div>
              </div>
              <Button
                onClick={onCreate}
                loading={creating}
                disabled={!selectedModel || exceedsBalance || stakeNum < 2}
                className="px-6 py-2.5"
              >
                {creating ? "Creating..." : "Lock & Stake"}
              </Button>
            </div>
            <p className="text-[10px] text-stone-600 mt-2">
              MOR locked, not spent. SDK auto-renews before expiry.
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
