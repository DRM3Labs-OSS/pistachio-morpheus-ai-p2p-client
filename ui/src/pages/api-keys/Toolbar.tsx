import { PageHeader } from "../../components/PageHeader";
import { ApiKeysIcon } from "../../components/nav/icons";

interface ToolbarProps {
  embedded?: boolean;
  onCreateGroup: () => void;
  onCreateKey: () => void;
}

/** Page header (or compact toolbar when embedded) with the create buttons. */
export function Toolbar({ embedded, onCreateGroup, onCreateKey }: ToolbarProps) {
  if (embedded) {
    return (
      <div className="flex items-center justify-end gap-2">
        <button
          onClick={onCreateGroup}
          className="px-3 py-1.5 bg-stone-800 hover:bg-stone-700 text-stone-300 text-xs font-medium border border-stone-700 rounded transition-colors"
        >
          + Group
        </button>
        <button
          onClick={onCreateKey}
          className="px-3 py-1.5 bg-green-600 hover:bg-green-500 text-white text-xs font-semibold rounded transition-colors"
        >
          + Create Key
        </button>
      </div>
    );
  }

  return (
    <PageHeader icon={<ApiKeysIcon />} title="API Keys">
      <div className="flex gap-2">
        <button
          onClick={onCreateGroup}
          className="px-3 py-2 bg-stone-800 hover:bg-stone-700 text-stone-300 text-xs font-medium border border-stone-700 transition-colors"
        >
          + Group
        </button>
        <button
          onClick={onCreateKey}
          className="px-4 py-2 bg-green-600 hover:bg-green-500 text-white text-sm font-semibold transition-colors"
        >
          + Create Gateway Key
        </button>
      </div>
    </PageHeader>
  );
}
