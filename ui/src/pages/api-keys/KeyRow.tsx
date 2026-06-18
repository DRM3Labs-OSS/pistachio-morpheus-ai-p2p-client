import { ClipboardIcon, TrashIcon } from "./icons";
import { maskKey, timeAgo } from "./helpers";
import type { ApiKey } from "./types";

interface KeyRowProps {
  apiKey: ApiKey;
  onCopy: (key: string) => void;
  onRevoke: (key: ApiKey) => void;
}

/** Render a single key row */
export function KeyRow({ apiKey, onCopy, onRevoke }: KeyRowProps) {
  return (
    <div className="px-4 py-3 border-b border-stone-800/50 last:border-0 hover:bg-stone-800/30 transition-colors">
      <div className="flex items-center justify-between mb-1 gap-2">
        <div className="flex items-center gap-2 min-w-0 flex-wrap">
          <code className="text-green-400 font-mono text-xs">
            {maskKey(apiKey.key)}
          </code>
          <span className="text-white text-sm font-medium truncate">
            {apiKey.name}
          </span>
          {apiKey.group_name && (
            <span className="text-stone-500 text-xs border border-stone-700 px-1.5 py-0.5 truncate max-w-[100px]">
              {apiKey.group_name}
            </span>
          )}
          <span
            className={`text-[10px] uppercase font-semibold px-1.5 py-0.5 flex-shrink-0 ${
              apiKey.role === "admin"
                ? "text-amber-400 bg-amber-500/10 border border-amber-500/30"
                : "text-blue-400 bg-blue-500/10 border border-blue-500/30"
            }`}
          >
            {apiKey.role}
          </span>
        </div>
        <div className="flex items-center gap-1 flex-shrink-0">
          <button
            onClick={() => onCopy(apiKey.key)}
            title="Copy key"
            className="p-1.5 text-blue-400 hover:text-blue-300 hover:bg-blue-500/10 rounded transition-colors"
          >
            <ClipboardIcon className="w-4 h-4" />
          </button>
          <button
            onClick={() => onRevoke(apiKey)}
            title="Revoke key"
            className="p-1.5 text-red-400 hover:text-red-300 hover:bg-red-500/10 rounded transition-colors"
          >
            <TrashIcon className="w-4 h-4" />
          </button>
        </div>
      </div>
      <div className="text-xs text-stone-400 truncate">
        Created {timeAgo(apiKey.created_at)} · Last used{" "}
        {timeAgo(apiKey.last_used_at)}
        {apiKey.notes && <span> · {apiKey.notes}</span>}
      </div>
    </div>
  );
}
