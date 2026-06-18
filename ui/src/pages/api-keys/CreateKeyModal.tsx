import { useState } from "react";
import { Modal } from "../../components/Modal";
import { StyledSelect } from "../../components/StyledSelect";
import type { ApiKey, Group } from "./types";
import type { CreateKeyPayload } from "./useApiKeys";

interface CreateKeyModalProps {
  isOpen: boolean;
  onClose: () => void;
  groups: Group[];
  onCreate: (payload: CreateKeyPayload) => Promise<ApiKey | null>;
  onCreated: (key: ApiKey) => void;
}

export function CreateKeyModal({
  isOpen,
  onClose,
  groups,
  onCreate,
  onCreated,
}: CreateKeyModalProps) {
  const [createName, setCreateName] = useState("");
  const [createGroup, setCreateGroup] = useState("");
  const [createRole, setCreateRole] = useState("inference");
  const [createNotes, setCreateNotes] = useState("");
  const [creating, setCreating] = useState(false);

  const reset = () => {
    setCreateName("");
    setCreateGroup("");
    setCreateRole("inference");
    setCreateNotes("");
  };

  const handleCreate = async () => {
    if (!createName.trim()) return;
    setCreating(true);
    try {
      const key = await onCreate({
        name: createName.trim(),
        group: createGroup || undefined,
        role: createRole,
        notes: createNotes.trim() || undefined,
      });
      if (key) {
        onClose();
        reset();
        onCreated(key);
      }
    } finally {
      setCreating(false);
    }
  };

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      title="Create Gateway API Key"
      size="md"
    >
      <div className="space-y-4">
        <div>
          <label className="text-[10px] uppercase tracking-wider text-stone-500 font-semibold block mb-1">
            Label
          </label>
          <input
            type="text"
            value={createName}
            onChange={(e) => setCreateName(e.target.value)}
            placeholder="e.g. Acme Corp Production"
            className="w-full px-3 py-2 bg-stone-800 border border-stone-700 text-white text-sm rounded placeholder-stone-500 focus:outline-none focus:border-green-500"
          />
        </div>

        <div>
          <label className="text-[10px] uppercase tracking-wider text-stone-500 font-semibold block mb-1">
            Group (optional)
          </label>
          <StyledSelect
            value={createGroup}
            onChange={(v) => setCreateGroup(v)}
            options={[
              { value: "", label: "No group" },
              ...groups.map((g) => ({ value: g.id, label: g.name })),
            ]}
          />
        </div>

        <div>
          <label className="text-[10px] uppercase tracking-wider text-stone-500 font-semibold block mb-1">
            Role
          </label>
          <div className="flex gap-2">
            <button
              onClick={() => setCreateRole("inference")}
              className={`flex-1 py-2 text-sm font-medium border transition-colors ${
                createRole === "inference"
                  ? "border-blue-500 text-blue-400 bg-blue-500/10"
                  : "border-stone-700 text-stone-500 hover:text-stone-300"
              }`}
            >
              Inference
            </button>
            <button
              onClick={() => setCreateRole("admin")}
              className={`flex-1 py-2 text-sm font-medium border transition-colors ${
                createRole === "admin"
                  ? "border-amber-500 text-amber-400 bg-amber-500/10"
                  : "border-stone-700 text-stone-500 hover:text-stone-300"
              }`}
            >
              Admin
            </button>
          </div>
          <p className="text-stone-600 text-[10px] mt-1">
            {createRole === "inference"
              ? "Can send chat requests only"
              : "Full access: sessions, wallet, logs, keys"}
          </p>
        </div>

        <div>
          <label className="text-[10px] uppercase tracking-wider text-stone-500 font-semibold block mb-1">
            Notes (optional)
          </label>
          <input
            type="text"
            value={createNotes}
            onChange={(e) => setCreateNotes(e.target.value)}
            placeholder="Internal reference"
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
            disabled={creating || !createName.trim()}
            className="flex-1 py-2 bg-green-600 hover:bg-green-500 disabled:bg-stone-700 disabled:text-stone-500 text-white text-sm font-semibold transition-colors"
          >
            {creating ? "Creating..." : "Create Key"}
          </button>
        </div>
      </div>
    </Modal>
  );
}
