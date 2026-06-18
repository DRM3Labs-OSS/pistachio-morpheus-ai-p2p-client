import { useState } from "react";
import { PageHeader } from "../../components/PageHeader";
import { ModelHealthIcon } from "../../components/nav/icons";
import { formatBytes } from "./helpers";
import type { DbStats } from "./types";

interface Props {
  stats: DbStats | null;
  onFlush: () => void;
  onClearRequest: () => void;
}

export function ModelHealthHeader({ stats, onFlush, onClearRequest }: Props) {
  const [showMenu, setShowMenu] = useState(false);

  return (
    <PageHeader icon={<ModelHealthIcon />} title="Model Health">
      <div className="flex items-center gap-3">
        {stats && (
          <span className="text-xs text-stone-400 bg-stone-800 border border-stone-700 rounded px-2.5 py-1">
            {stats.trace_count.toLocaleString()} traces,{" "}
            {formatBytes(stats.db_size_bytes)}
          </span>
        )}
        <div className="relative">
          <button
            onClick={() => setShowMenu(!showMenu)}
            className="p-1.5 rounded border border-stone-700 hover:border-stone-500 text-stone-400 hover:text-white transition-all"
            title="Model health actions"
          >
            <svg
              className="w-4 h-4"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
              strokeLinecap="round"
              strokeLinejoin="round"
            >
              <circle cx="12" cy="12" r="3" />
              <path d="M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 010 2.83 2 2 0 01-2.83 0l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 01-4 0v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 01-2.83 0 2 2 0 010-2.83l.06-.06A1.65 1.65 0 004.68 15a1.65 1.65 0 00-1.51-1H3a2 2 0 010-4h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 012.83-2.83l.06.06A1.65 1.65 0 009 4.68a1.65 1.65 0 001-1.51V3a2 2 0 014 0v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 012.83 2.83l-.06.06A1.65 1.65 0 0019.4 9a1.65 1.65 0 001.51 1H21a2 2 0 010 4h-.09a1.65 1.65 0 00-1.51 1z" />
            </svg>
          </button>
          {showMenu && (
            <div className="absolute right-0 top-full mt-1 bg-stone-800 border border-stone-700 rounded shadow-xl z-20 min-w-[200px]">
              <button
                onClick={() => {
                  onFlush();
                  setShowMenu(false);
                }}
                className="w-full text-left px-4 py-2 text-sm text-stone-300 hover:bg-stone-700 transition-colors"
              >
                <span className="font-medium">Compact</span>
                <span className="block text-xs text-stone-500">
                  Write pending data to disk
                </span>
              </button>
              <button
                onClick={() => {
                  onClearRequest();
                  setShowMenu(false);
                }}
                className="w-full text-left px-4 py-2 text-sm text-red-400 hover:bg-stone-700 transition-colors border-t border-stone-700"
              >
                <span className="font-medium">Clear all data</span>
                <span className="block text-xs text-stone-500">
                  Delete all health traces and stats
                </span>
              </button>
            </div>
          )}
        </div>
      </div>
    </PageHeader>
  );
}
