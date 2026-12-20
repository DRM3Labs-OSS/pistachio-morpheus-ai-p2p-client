import { Modal } from "../../components/Modal";
import type { ModelSpec } from "../../types";

interface StakeModalProps {
  isOpen: boolean;
  stakeModel: ModelSpec | null;
  viewMode: string;
  onClose: () => void;
  onNavigate: (path: string) => void;
}

export function StakeModal({
  isOpen,
  stakeModel,
  viewMode,
  onClose,
  onNavigate,
}: StakeModalProps) {
  return (
    <Modal isOpen={isOpen} onClose={onClose} title="No Active Session" size="sm">
      <div className="space-y-4">
        <p className="text-stone-300">
          You need an active staked session to test{" "}
          <span className="text-green-400 font-medium">
            {stakeModel?.displayName}
          </span>
          .
        </p>
        <div className="bg-stone-800 rounded-lg p-4 border border-stone-700">
          <h4 className="text-sm font-medium text-white mb-2">How to stake:</h4>
          <ol className="text-sm text-stone-400 space-y-1 list-decimal list-inside">
            <li>Go to the Sessions page</li>
            <li>Select a model to stake</li>
            <li>Choose number of sessions (1 session = 2 MOR)</li>
            <li>Confirm the stake transaction</li>
          </ol>
        </div>
        <div className="flex gap-3 pt-2">
          <button
            onClick={() => {
              onClose();
              onNavigate(`/${viewMode}/sessions`);
            }}
            className="flex-1 flex items-center justify-center gap-2 px-4 py-2 bg-green-600 hover:bg-green-500 text-white font-medium rounded-lg transition-colors"
          >
            Go to Sessions
          </button>
          <button
            onClick={onClose}
            className="px-4 py-2 text-stone-400 hover:text-white transition-colors"
          >
            Cancel
          </button>
        </div>
      </div>
    </Modal>
  );
}
