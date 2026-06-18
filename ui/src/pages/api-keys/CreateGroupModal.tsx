import { useState } from "react";
import { Modal } from "../../components/Modal";
import type { CreateGroupPayload } from "./useApiKeys";

interface CreateGroupModalProps {
  isOpen: boolean;
  onClose: () => void;
  onCreate: (payload: CreateGroupPayload) => Promise<boolean>;
}

export function CreateGroupModal({
  isOpen,
  onClose,
  onCreate,
}: CreateGroupModalProps) {
  const [groupName, setGroupName] = useState("");
  const [groupNotes, setGroupNotes] = useState("");
  const [creating, setCreating] = useState(false);

  const handleCreate = async () => {
    if (!groupName.trim()) return;
    setCreating(true);
    try {
      const ok = await onCreate({
        name: groupName.trim(),
        notes: groupNotes.trim() || undefined,
      });
      if (ok) {
        onClose();
        setGroupName("");
        setGroupNotes("");
      }
    } finally {
      setCreating(false);
    }
  };

  return (
    <Modal isOpen={isOpen} onClose={onClose} title="Create Group" size="sm">
      <div className="space-y-4">
        <div>
          <label className="text-[10px] uppercase tracking-wider text-stone-500 font-semibold block mb-1">
            Group Name
          </label>
          <input
            type="text"
            value={groupName}
            onChange={(e) => setGroupName(e.target.value)}
            placeholder="e.g. Acme Corp"
            className="w-full px-3 py-2 bg-stone-800 border border-stone-700 text-white text-sm rounded placeholder-stone-500 focus:outline-none focus:border-green-500"
          />
        </div>
        <div>
          <label className="text-[10px] uppercase tracking-wider text-stone-500 font-semibold block mb-1">
            Notes (optional)
          </label>
          <input
            type="text"
            value={groupNotes}
            onChange={(e) => setGroupNotes(e.target.value)}
            placeholder="Description"
            className="w-full px-3 py-2 bg-stone-800 border border-stone-700 text-white text-sm rounded placeholder-stone-500 focus:outline-none focus:border-green-500"
          />
        </div>
        <div className="flex gap-2 pt-2">
          <button
            onClick={onClose}
            className="flex-1 py-2 bg-stone-800 hover:bg-stone-700 text-stone-300 text-sm border border-stone-700 transition-colors"
          >
            Cancel
          </button>
          <button
            onClick={handleCreate}
            disabled={!groupName.trim()}
            className="flex-1 py-2 bg-green-600 hover:bg-green-500 disabled:bg-stone-700 disabled:text-stone-500 text-white text-sm font-semibold transition-colors"
          >
            {creating ? "Creating..." : "Create"}
          </button>
        </div>
      </div>
    </Modal>
  );
}
