import { Modal } from "../../components/Modal";
import { Button } from "../../components/Button";
import type { Message } from "./ChatMessageList";
import { useStakeSession } from "./useStakeSession";

interface ChatStakeModalProps {
  isOpen: boolean;
  onClose: () => void;
  selectedModel: string;
  selectedModelName: string;
  messages: Message[];
  setMessages: React.Dispatch<React.SetStateAction<Message[]>>;
  pendingMessageRef: React.MutableRefObject<string | null>;
  setInput: (value: string) => void;
  addLaneToModel: (modelId: string) => void;
}

const DURATION_PRESETS = [
  { label: "1 hr", mor: 27 },
  { label: "4 hrs", mor: 106 },
  { label: "24 hrs", mor: 636 },
  { label: "48 hrs", mor: 1271 },
];

function formatDuration(stakeAmount: number): string {
  const secs = stakeAmount * 136;
  if (secs >= 86400)
    return `~${Math.floor(secs / 86400)}d ${Math.round((secs % 86400) / 3600)}h`;
  if (secs >= 3600)
    return `~${Math.floor(secs / 3600)}h ${Math.round((secs % 3600) / 60)}m`;
  return `~${Math.round(secs / 60)}m`;
}

export function ChatStakeModal({
  isOpen,
  onClose,
  selectedModel,
  selectedModelName,
  messages: _messages,
  setMessages,
  pendingMessageRef,
  setInput,
  addLaneToModel,
}: ChatStakeModalProps) {
  const {
    stakeAmount,
    setStakeAmount,
    staking,
    stakeError,
    setStakeError,
    handleStake,
  } = useStakeSession({
    selectedModel,
    setMessages,
    pendingMessageRef,
    setInput,
    addLaneToModel,
    onClose,
  });

  const durationSecs = stakeAmount * 136;
  const durationColor =
    durationSecs >= 86400
      ? "text-green-400"
      : durationSecs >= 3600
        ? "text-yellow-400"
        : "text-red-400";

  return (
    <Modal
      isOpen={isOpen}
      onClose={() => {
        onClose();
        setStakeError(null);
      }}
      title="Stake MOR to Chat"
      size="sm"
    >
      <div className="space-y-4">
        <p className="text-stone-300">
          Stake MOR tokens to create a session for{" "}
          <span className="text-green-400 font-medium">
            {selectedModelName}
          </span>
          .
        </p>

        <div className="bg-stone-800 rounded-lg p-4 border border-stone-700">
          <label className="block text-sm text-stone-400 mb-2">
            Session Duration
          </label>
          <div className="flex flex-wrap gap-2 mb-3">
            {DURATION_PRESETS.map((p) => (
              <button
                key={p.label}
                onClick={() => setStakeAmount(p.mor)}
                disabled={staking}
                className={`px-3 py-1.5 text-xs border rounded transition-colors ${
                  Math.abs(stakeAmount - p.mor) < 2
                    ? "bg-green-500/20 border-green-500 text-green-400"
                    : "border-stone-600 text-stone-400 hover:border-stone-400 hover:text-white"
                }`}
              >
                {p.label} <span className="opacity-60">({p.mor} MOR)</span>
              </button>
            ))}
          </div>
          <div className="flex items-center gap-3">
            <input
              type="number"
              min="2"
              step="1"
              value={stakeAmount === 0 ? "" : stakeAmount}
              onChange={(e) => {
                const v = e.target.value;
                if (v === "") {
                  setStakeAmount(0);
                  return;
                }
                const n = parseFloat(v);
                if (!isNaN(n)) setStakeAmount(n);
              }}
              disabled={staking}
              className="w-28 bg-stone-700 border border-stone-600 rounded px-3 py-2 text-white text-lg font-mono"
            />
            <span className="text-stone-400 text-sm">MOR</span>
            <span className="text-stone-500 text-sm">=</span>
            <span className={`text-sm font-medium ${durationColor}`}>
              {formatDuration(stakeAmount)}
            </span>
          </div>
          <p className="text-xs text-stone-500 mt-2">
            MOR locked temporarily, not spent. Returned when session ends.
            Auto-renews.
          </p>
        </div>

        {stakeError && (
          <div className="bg-red-900/30 border border-red-500/50 rounded-lg p-3 text-red-300 text-sm">
            {stakeError}
          </div>
        )}

        {staking && (
          <div className="bg-stone-800 rounded-lg p-4 border border-green-500/30">
            <div className="flex items-center gap-3">
              <div className="animate-spin w-5 h-5 border-2 border-green-500 border-t-transparent rounded-full" />
              <div>
                <p className="text-white font-medium">Creating session...</p>
                <p className="text-xs text-stone-400">
                  This may take a minute (blockchain confirmation)
                </p>
              </div>
            </div>
          </div>
        )}

        <div className="flex gap-3 pt-2">
          <Button
            variant="primary"
            className="flex-1"
            disabled={staking || stakeAmount < 2}
            onClick={handleStake}
          >
            {staking ? "Staking..." : `Stake ${stakeAmount || 0} MOR`}
          </Button>
          <Button
            variant="ghost"
            onClick={() => {
              onClose();
              setStakeError(null);
            }}
            disabled={staking}
          >
            Cancel
          </Button>
        </div>
      </div>
    </Modal>
  );
}
