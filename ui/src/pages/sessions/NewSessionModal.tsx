import { Button } from "../../components/Button";
import { Dropdown } from "../../components/Dropdown";
import {
  type MarketProvider,
  MIN_STAKE_MOR,
  formatDuration,
  formatStakeInput,
  secondsPerMorForPrice,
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
  const selectedBid = providerModels.find((b) => b.model === selectedModel);
  const secsPerMor = secondsPerMorForPrice(selectedBid?.priceMorPerDay);
  const stakeNum = parseFloat(stakeAmount) || 0;
  const exceedsBalance = availableMor > 0 && stakeNum > availableMor;
  const currentSeconds = stakeNum * secsPerMor;
  const shortSession = stakeNum > 0 && currentSeconds < 300;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm animate-fade-in"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="bg-stone-900 border border-stone-800 rounded-lg shadow-2xl shadow-black/80 shadow-[inset_0_1px_0_rgba(255,255,255,0.04)] w-full max-w-lg max-h-[90vh] overflow-y-auto mx-4">
        {/* Modal header */}
        <div className="flex items-center justify-between px-5 py-4 border-b border-stone-800">
          <div>
            <h2 className="text-base font-semibold text-white tracking-tight">
              Open Staked Session
            </h2>
            <p className="text-xs text-stone-400 mt-0.5">
              1 session = 1 concurrent lane. MOR is refundable collateral, not spent.
            </p>
          </div>
          <button
            onClick={onClose}
            className="rounded p-1.5 text-stone-400 hover:text-white hover:bg-stone-800 transition-colors"
            aria-label="Close modal"
          >
            <svg className="w-4 h-4" fill="currentColor" viewBox="0 0 20 20">
              <path
                fillRule="evenodd"
                d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"
                clipRule="evenodd"
              />
            </svg>
          </button>
        </div>

        {/* Modal body */}
        <div className="px-5 py-5 space-y-5">
          {/* Provider */}
          <div className="space-y-1.5">
            <label className="text-[11px] text-stone-400 uppercase tracking-wider font-medium">
              Provider
            </label>
            <Dropdown
              value={selectedProvider}
              onChange={(v) => {
                setSelectedProvider(v);
                setSelectedModel("");
                setStakeAmount("");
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
              <label className="text-[11px] text-stone-400 uppercase tracking-wider font-medium">
                Model
              </label>
              <Dropdown
                value={selectedModel}
                onChange={(m) => {
                  setSelectedModel(m);
                  const bid = providerModels.find((b) => b.model === m);
                  if (bid) {
                    const spm = secondsPerMorForPrice(bid.priceMorPerDay);
                    const mor30m = Math.max(MIN_STAKE_MOR, 1800 / spm);
                    setStakeAmount(formatStakeInput(mor30m));
                  }
                }}
                options={providerModels
                  .filter((b) => b.model && b.model.trim().length > 0)
                  .map((b) => {
                    const spm = secondsPerMorForPrice(b.priceMorPerDay);
                    const mor30m = formatStakeInput(
                      Math.max(MIN_STAKE_MOR, 1800 / spm),
                    );
                    return {
                      value: b.model,
                      label: b.model,
                      description: `${mor30m} MOR / 30m`,
                    };
                  })}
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
              priceMorPerDay={selectedBid?.priceMorPerDay}
            />
          )}
        </div>

        {/* Modal footer */}
        {selectedModel && (
          <div className="px-5 py-4 border-t border-stone-800 bg-stone-950/60">
            <div className="flex items-center justify-between gap-4">
              <div className="flex items-center gap-5">
                <div>
                  <div className="text-[10px] text-stone-500 uppercase tracking-wider">
                    Est. Duration
                  </div>
                  <div
                    className={`text-lg font-mono font-semibold tabular-nums ${shortSession ? "text-amber-400" : "text-white"}`}
                  >
                    {stakeNum > 0 ? formatDuration(currentSeconds) : "--"}
                  </div>
                </div>
                <div className="h-8 w-px bg-stone-800" />
                <div>
                  <div className="text-[10px] text-stone-500 uppercase tracking-wider">
                    Collateral
                  </div>
                  <div className="text-lg font-mono font-semibold tabular-nums text-amber-400">
                    {stakeNum > 0 ? `${stakeNum} MOR` : "--"}
                  </div>
                </div>
              </div>
              <Button
                onClick={onCreate}
                loading={creating}
                disabled={
                  !selectedModel || exceedsBalance || stakeNum < MIN_STAKE_MOR
                }
                className="px-5 py-2"
              >
                {creating ? "Staking..." : "Lock & Open Lane"}
              </Button>
            </div>
            <p className="text-[11px] text-stone-500 mt-2.5">
              {shortSession
                ? "Under 5 minutes — increase stake slightly so the provider accepts the session."
                : "Let sessions expire naturally — Auto-Reclaim settles cleanly and Auto-Withdraw sweeps MOR back after the ~24h Base Diamond hold."}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
