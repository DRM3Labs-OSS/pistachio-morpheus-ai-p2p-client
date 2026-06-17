import { COMMON_CAPABILITIES, capabilityEquals } from "./helpers";
import type { RpcCapability, GetResponse } from "./types";

// New-endpoint form plus reset-to-default control.
export function RpcAddForm({
  newUrl,
  setNewUrl,
  newLabel,
  setNewLabel,
  newCaps,
  newMaxRps,
  setNewMaxRps,
  saving,
  source,
  toggleCap,
  onAdd,
  onResetToDefaults,
}: {
  newUrl: string;
  setNewUrl: (v: string) => void;
  newLabel: string;
  setNewLabel: (v: string) => void;
  newCaps: RpcCapability[];
  newMaxRps: string;
  setNewMaxRps: (v: string) => void;
  saving: boolean;
  source: GetResponse["source"];
  toggleCap: (cap: RpcCapability) => void;
  onAdd: () => void;
  onResetToDefaults: () => void;
}) {
  return (
    <div className="mt-6 pt-4 border-t border-stone-800/60">
      <h4 className="text-sm font-semibold text-white mb-3">Add endpoint</h4>
      <div className="space-y-3">
        <input
          type="text"
          value={newUrl}
          onChange={(e) => setNewUrl(e.target.value)}
          placeholder="https://..."
          className="w-full bg-stone-950 border border-stone-800 rounded px-3 py-2 text-sm text-white placeholder-stone-600 font-mono focus:border-green-600 focus:outline-none"
          spellCheck={false}
        />
        <div className="grid grid-cols-2 gap-3">
          <input
            type="text"
            value={newLabel}
            onChange={(e) => setNewLabel(e.target.value)}
            placeholder="label (optional)"
            className="bg-stone-950 border border-stone-800 rounded px-3 py-2 text-sm text-white placeholder-stone-600 font-mono focus:border-green-600 focus:outline-none"
            spellCheck={false}
          />
          <input
            type="text"
            inputMode="numeric"
            value={newMaxRps}
            onChange={(e) => setNewMaxRps(e.target.value.replace(/\D/g, ""))}
            placeholder="max_rps hint (optional)"
            className="bg-stone-950 border border-stone-800 rounded px-3 py-2 text-sm text-white placeholder-stone-600 font-mono focus:border-green-600 focus:outline-none"
          />
        </div>
        <div>
          <div className="text-xs text-stone-500 mb-1">
            Capabilities (optional, leave empty if the endpoint supports
            everything):
          </div>
          <div className="flex flex-wrap gap-2">
            {COMMON_CAPABILITIES.map((c) => {
              const active = newCaps.some((cap) =>
                capabilityEquals(cap, c.id),
              );
              return (
                <button
                  key={c.label}
                  type="button"
                  onClick={() => toggleCap(c.id)}
                  className={`px-2 py-1 text-xs font-mono rounded border ${
                    active
                      ? "bg-green-900/40 border-green-700 text-green-300"
                      : "bg-stone-950 border-stone-800 text-stone-400 hover:text-stone-200"
                  }`}
                >
                  {c.label}
                </button>
              );
            })}
          </div>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={onAdd}
            disabled={saving || !newUrl.trim()}
            className="px-4 py-2 text-xs font-mono tracking-wide text-black bg-green-500 hover:bg-green-400 rounded disabled:opacity-40 disabled:cursor-not-allowed"
          >
            {saving ? "SAVING..." : "ADD"}
          </button>
          {source === "store" && (
            <button
              onClick={onResetToDefaults}
              disabled={saving}
              className="px-4 py-2 text-xs font-mono tracking-wide text-stone-400 hover:text-stone-200 border border-stone-800 rounded"
              title="Clear the saved list and fall back to env or default"
            >
              Reset to default
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
