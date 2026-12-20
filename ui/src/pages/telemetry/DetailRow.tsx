import { formatMs } from "./format";
import type { TelemetryEvent } from "./types";

export function DetailRow({
  e,
  onFilterSession,
}: {
  e: TelemetryEvent;
  onFilterSession: (v: string) => void;
}) {
  return (
    <tr className="bg-stone-950/60 border-b border-stone-800/20">
      <td colSpan={11} className="px-4 py-2.5 space-y-1.5 text-[11px]">
        {e.session_id && (
          <div className="flex gap-2">
            <span className="text-stone-500 shrink-0 w-16">Session:</span>
            <span className="font-mono text-stone-300 break-all">
              {e.session_id}
            </span>
          </div>
        )}
        {e.provider && (
          <div className="flex gap-2">
            <span className="text-stone-500 shrink-0 w-16">Provider:</span>
            <span className="font-mono text-stone-300 break-all">
              {e.provider}
            </span>
            {e.provider_endpoint && (
              <span className="font-mono text-cyan-400 ml-2">
                ({e.provider_endpoint})
              </span>
            )}
          </div>
        )}
        <div className="flex flex-wrap gap-x-6 gap-y-1 pt-1">
          {e.total_ms != null && (
            <div>
              <span className="text-stone-500">Total:</span>{" "}
              <span className="font-mono text-cyan-400">
                {formatMs(e.total_ms)}
              </span>
            </div>
          )}
          {e.provider_ms != null && (
            <div>
              <span className="text-stone-500">Provider:</span>{" "}
              <span className="font-mono text-stone-300">
                {formatMs(e.provider_ms)}
              </span>
            </div>
          )}
          {e.connect_ms != null && (
            <div>
              <span className="text-stone-500">Connect:</span>{" "}
              <span className="font-mono text-stone-300">{e.connect_ms}ms</span>
            </div>
          )}
          {e.write_ms != null && (
            <div>
              <span className="text-stone-500">Write:</span>{" "}
              <span className="font-mono text-stone-300">{e.write_ms}ms</span>
            </div>
          )}
          {e.read_ms != null && (
            <div>
              <span className="text-stone-500">Read:</span>{" "}
              <span className="font-mono text-stone-300">{e.read_ms}ms</span>
            </div>
          )}
          {e.attempt != null && (
            <div>
              <span className="text-stone-500">Attempt:</span>{" "}
              <span className="font-mono text-stone-300">{e.attempt}</span>
            </div>
          )}
          {e.source && (
            <div>
              <span className="text-stone-500">Source:</span>{" "}
              <span className="font-mono text-stone-300">{e.source}</span>
            </div>
          )}
          {e.trace_id && (
            <div>
              <span className="text-stone-500">Trace:</span>{" "}
              <button
                className="font-mono text-cyan-400 hover:text-cyan-300"
                onClick={() => onFilterSession(e.trace_id || "")}
              >
                {e.trace_id}
              </button>
            </div>
          )}
          {e.bid_id && (
            <div>
              <span className="text-stone-500">Bid:</span>{" "}
              <span className="font-mono text-stone-300">
                {e.bid_id.slice(0, 18)}...
              </span>
            </div>
          )}
          {e.tx_hash && (
            <div>
              <span className="text-stone-500">TX:</span>{" "}
              <span className="font-mono text-stone-300">{e.tx_hash}</span>
            </div>
          )}
          {e.stake_mor != null && (
            <div>
              <span className="text-stone-500">Stake:</span>{" "}
              <span className="font-mono text-amber-400">
                {e.stake_mor} MOR
              </span>
            </div>
          )}
        </div>
        {e.error && (
          <div className="flex gap-2 pt-1">
            <span className="text-stone-500 shrink-0 w-16">Error:</span>
            <span className="font-mono text-red-400 break-all">{e.error}</span>
            {e.error_class && (
              <span className="font-mono text-red-300 shrink-0 ml-2">
                [{e.error_class}]
              </span>
            )}
          </div>
        )}
      </td>
    </tr>
  );
}
