import { useState } from "react";
import { CardContent } from "../../components/Card";
import { TestPill } from "./TestPill";
import { parseHost } from "./blacklist-types";
import { useBlacklist } from "./useBlacklist";

export function Blacklist() {
  const [open, setOpen] = useState(false);
  const {
    selectedProvider,
    setSelectedProvider,
    excluded,
    health,
    sessionCounts,
    saving,
    toast,
    provider,
    bids,
    save,
    toggle,
    toggleSort,
    sorted,
    sortedProviders,
    excludedCount,
    arrow,
  } = useBlacklist();

  return (
    <>
      <div className="bg-stone-900 border border-stone-700/50 rounded-lg overflow-hidden">
        <button
          onClick={() => setOpen(!open)}
          className="flex items-center gap-3 w-full text-left px-4 py-3 hover:bg-stone-800/30 transition-colors rounded-lg"
        >
          <svg
            className={`w-3.5 h-3.5 text-stone-500 transition-transform shrink-0 ${open ? "rotate-90" : ""}`}
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M9 5l7 7-7 7"
            />
          </svg>
          <span className="text-red-400 shrink-0">
            <svg
              className="w-4 h-4"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={1.5}
                d="M18.364 18.364A9 9 0 005.636 5.636m12.728 12.728A9 9 0 015.636 5.636m12.728 12.728L5.636 5.636"
              />
            </svg>
          </span>
          <div className="min-w-0">
            <div className="text-sm font-semibold text-stone-200">
              Blacklist
            </div>
            <div className="text-[11px] text-stone-500">{`${excludedCount} of ${bids.length} models excluded${provider ? ` on ${parseHost(provider.endpoint)}` : ""}`}</div>
          </div>
        </button>
        {open && (
          <CardContent>
            <div className="flex flex-wrap gap-1.5 mb-4">
              {sortedProviders.map((p) => (
                <button
                  key={p.address}
                  onClick={() => setSelectedProvider(p.address)}
                  className={`text-xs px-2.5 py-1 rounded-lg border transition-colors ${p.address === selectedProvider ? "border-green-500 bg-green-500/10 text-green-400" : "border-stone-700 text-stone-400 hover:border-stone-500"}`}
                >
                  {parseHost(p.endpoint)} ({p.bids.length})
                </button>
              ))}
            </div>

            <div className="flex items-center gap-3 mb-3">
              <button
                onClick={() =>
                  save(
                    new Set(
                      [...excluded].filter(
                        (m) => !bids.some((b) => b.model === m),
                      ),
                    ),
                  )
                }
                className="text-xs text-blue-400 hover:text-blue-300"
              >
                Include All
              </button>
              <button
                onClick={() =>
                  save(new Set([...excluded, ...bids.map((b) => b.model)]))
                }
                className="text-xs text-blue-400 hover:text-blue-300"
              >
                Exclude All
              </button>
              {saving && (
                <span className="text-xs text-stone-500">Saving...</span>
              )}
            </div>

            {/* Header */}
            <div className="grid grid-cols-[1fr_50px_1fr] gap-x-2 px-3 pb-1 text-[10px] text-stone-500 uppercase tracking-wider border-b border-stone-800">
              <button
                onClick={() => toggleSort("model")}
                className="text-left hover:text-stone-300"
              >
                Model{arrow("model")}
              </button>
              <button
                onClick={() => toggleSort("sessions")}
                className="text-center hover:text-stone-300"
              >
                Sess{arrow("sessions")}
              </button>
              <button
                onClick={() => toggleSort("health")}
                className="text-left hover:text-stone-300"
              >
                Health{arrow("health")}
              </button>
            </div>

            {/* Rows */}
            <div className="space-y-0">
              {sorted.map((b) => {
                const isExcluded = excluded.has(b.model);
                const h = health.get(b.model.toLowerCase());
                const lanes = sessionCounts.get(b.model.toLowerCase()) || 0;
                return (
                  <label
                    key={b.model}
                    className={`grid grid-cols-[1fr_50px_1fr] gap-x-2 items-center px-3 py-1.5 cursor-pointer transition-colors rounded ${isExcluded ? "bg-red-950/20" : "hover:bg-stone-800/30"}`}
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span
                        onClick={(e) => {
                          e.preventDefault();
                          toggle(b.model);
                        }}
                        className={`w-4 h-4 rounded border flex-shrink-0 flex items-center justify-center cursor-pointer transition-colors ${isExcluded ? "bg-red-500 border-red-500" : "border-stone-600 hover:border-stone-400"}`}
                      >
                        {isExcluded && (
                          <svg
                            className="w-2.5 h-2.5 text-white"
                            fill="none"
                            stroke="currentColor"
                            viewBox="0 0 24 24"
                          >
                            <path
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              strokeWidth={3}
                              d="M5 13l4 4L19 7"
                            />
                          </svg>
                        )}
                      </span>
                      <span
                        className={`text-xs font-mono truncate ${isExcluded ? "text-stone-500 line-through" : "text-stone-200"}`}
                      >
                        {b.model}
                      </span>
                    </div>
                    <div className="text-center">
                      <span
                        className={`text-xs font-mono ${lanes > 0 ? "text-green-400" : "text-stone-600"}`}
                      >
                        {lanes}
                      </span>
                    </div>
                    <TestPill
                      total={h?.total_tests || 0}
                      passed={h?.alive_count || 0}
                      failed={h?.fail_count || 0}
                    />
                  </label>
                );
              })}
              {bids.length === 0 && (
                <p className="text-xs text-stone-500 py-3 px-3">
                  No models from this provider.
                </p>
              )}
            </div>
          </CardContent>
        )}
      </div>
      {toast && (
        <div
          className={`fixed bottom-6 right-6 px-4 py-2 rounded-lg text-sm font-mono z-50 shadow-lg border ${
            toast.ok
              ? "bg-green-900 border-green-700 text-green-300"
              : "bg-red-900 border-red-700 text-red-300"
          }`}
        >
          {toast.msg}
        </div>
      )}
    </>
  );
}
