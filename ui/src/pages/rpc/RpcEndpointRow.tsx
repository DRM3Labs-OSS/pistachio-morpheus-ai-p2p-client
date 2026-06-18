import type { EndpointView, GetResponse, TestResponse } from "./types";

// One configured RPC endpoint row: priority, controls, capabilities, test result.
export function RpcEndpointRow({
  ep,
  index,
  count,
  source,
  saving,
  result,
  onMove,
  onTest,
  onDelete,
}: {
  ep: EndpointView;
  index: number;
  count: number;
  source: GetResponse["source"];
  saving: boolean;
  result: TestResponse | "loading" | undefined;
  onMove: (index: number, direction: -1 | 1) => void;
  onTest: (url: string) => void;
  onDelete: (url: string) => void;
}) {
  return (
    <div className="border border-stone-800 rounded px-3 py-2 bg-stone-950/40">
      <div className="flex items-center gap-2 flex-wrap">
        <span className="text-stone-500 text-xs font-mono w-6">
          #{index + 1}
        </span>
        <span className="text-white text-sm font-mono truncate flex-1 min-w-0">
          {ep.url}
        </span>
        {ep.label && (
          <span className="text-xs px-2 py-0.5 bg-stone-800 border border-stone-700 rounded text-stone-300">
            {ep.label}
          </span>
        )}
        <div className="flex items-center gap-1">
          <button
            disabled={index === 0 || saving || source !== "store"}
            onClick={() => onMove(index, -1)}
            className="px-2 py-1 text-xs text-stone-300 hover:text-white border border-stone-700 rounded disabled:opacity-30 disabled:cursor-not-allowed"
            title="Move up"
          >
            ↑
          </button>
          <button
            disabled={index === count - 1 || saving || source !== "store"}
            onClick={() => onMove(index, 1)}
            className="px-2 py-1 text-xs text-stone-300 hover:text-white border border-stone-700 rounded disabled:opacity-30 disabled:cursor-not-allowed"
            title="Move down"
          >
            ↓
          </button>
          <button
            disabled={saving}
            onClick={() => onTest(ep.url)}
            className="px-2 py-1 text-xs text-green-400 hover:text-green-300 border border-green-900 rounded"
          >
            {result === "loading" ? "Testing..." : "Test"}
          </button>
          <button
            disabled={saving || source !== "store"}
            onClick={() => onDelete(ep.url)}
            className="px-2 py-1 text-xs text-red-400 hover:text-red-300 border border-red-900 rounded disabled:opacity-30 disabled:cursor-not-allowed"
            title={
              source !== "store"
                ? "Save the current list before deleting"
                : "Delete"
            }
          >
            Delete
          </button>
        </div>
      </div>
      {ep.capabilities.length > 0 && (
        <div className="mt-1 text-[10px] text-stone-500 font-mono flex flex-wrap gap-1">
          {ep.capabilities.map((c, idx) => (
            <span
              key={idx}
              className="px-1.5 py-0.5 bg-stone-900 border border-stone-800 rounded"
            >
              {typeof c === "string" ? c : c.other}
            </span>
          ))}
        </div>
      )}
      {ep.max_rps != null && (
        <div className="mt-1 text-[10px] text-stone-500">
          max_rps hint: {ep.max_rps}
        </div>
      )}
      {result && result !== "loading" && (
        <div
          className={`mt-2 text-xs font-mono ${result.ok ? "text-green-400" : "text-red-400"}`}
        >
          {result.ok ? (
            <>
              OK: chain_id {result.chain_id ?? "?"}, block{" "}
              {result.block_number ?? "?"}, {result.latency_ms}ms
            </>
          ) : (
            <>
              FAILED ({result.latency_ms}ms): {result.error}
            </>
          )}
        </div>
      )}
    </div>
  );
}
