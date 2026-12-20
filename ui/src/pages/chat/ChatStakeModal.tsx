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

const STAKE_PRESETS = [
  { label: "1 MOR", mor: 1 },
  { label: "5 MOR", mor: 5 },
  { label: "20 MOR", mor: 20 },
  { label: "50 MOR", mor: 50 },
];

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

  return (
    <Modal
      isOpen={isOpen}
      onClose={() => {
        onClose();
        setStakeError(null);
      }}
      title="Quick-Stake MOR to Chat"
      size="sm"
    >
      <div className="space-y-4">
        <p className="text-stone-300">
          Open a Morpheus P2P session lane for{" "}
          <span className="text-green-400 font-medium">
            {selectedModelName}
          </span>
          .
        </p>

        <div className="bg-stone-800 rounded-lg p-4 border border-stone-700">
          <label className="block text-sm text-stone-400 mb-2">
            Stake Amount (duration depends on provider bid rate)
          </label>
          <div className="flex flex-wrap gap-2 mb-3">
            {STAKE_PRESETS.map((p) => (
              <button
                key={p.label}
                type="button"
                onClick={() => setStakeAmount(p.mor)}
                disabled={staking}
                className={`px-3 py-1.5 text-xs border rounded transition-colors ${
                  Math.abs(stakeAmount - p.mor) < 0.05
                    ? "bg-green-500/20 border-green-500 text-green-400"
                    : "border-stone-600 text-stone-400 hover:border-stone-400 hover:text-white"
                }`}
              >
                {p.label}
              </button>
            ))}
          </div>
          <div className="flex items-center gap-3">
            <input
              type="number"
              min="0.1"
              step="0.5"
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
          </div>
          <p className="text-xs text-stone-400 mt-2 leading-relaxed">
            Refundable collateral — not spent. When the session expires and
            closes, Base Diamond holds returned MOR for ~24h before
            Auto-Withdraw sweeps it back to your liquid wallet.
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
            disabled={staking || stakeAmount < 0.1}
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
