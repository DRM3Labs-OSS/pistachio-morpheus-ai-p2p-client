/** Provider/provenance metadata panel for an API Playground response. */
import { useNavigate } from "react-router-dom";

export interface PlaygroundMetadata {
  pistachio?: any;
  provenance?: any;
  provenance_aggregate?: any;
}

export function MetadataPanel({ metadata }: { metadata: PlaygroundMetadata }) {
  const navigate = useNavigate();
  return (
    <div className="px-3 py-2 border-b border-stone-700/30 space-y-2">
      {metadata.pistachio && (
        <div>
          <div className="text-[10px] uppercase tracking-widest text-green-400 font-semibold mb-1">
            Pistachio
          </div>
          <div className="flex flex-wrap gap-x-4 gap-y-1 text-[11px] font-mono">
            {metadata.pistachio.provider && (
              <span>
                <span className="text-stone-400">provider:</span>{" "}
                <span className="text-cyan-400">
                  {String(metadata.pistachio.provider).slice(0, 10)}...
                </span>
              </span>
            )}
            {metadata.pistachio.latency_ms != null && (
              <span>
                <span className="text-stone-400">latency:</span>{" "}
                <span className="text-pink-400">
                  {metadata.pistachio.latency_ms}ms
                </span>
              </span>
            )}
            {(metadata.pistachio.stake_mor || metadata.pistachio.stake) && (
              <span>
                <span className="text-stone-400">stake:</span>{" "}
                <span className="text-green-400">
                  {metadata.pistachio.stake_mor
                    ? `${metadata.pistachio.stake_mor} MOR`
                    : `${(parseFloat(metadata.pistachio.stake) / 1e18).toFixed(4)} MOR`}
                </span>
              </span>
            )}
            {(metadata.pistachio.session_id || metadata.pistachio.sessionId) && (
              <span>
                <span className="text-stone-400">session:</span>{" "}
                <span className="text-stone-400">
                  {String(
                    metadata.pistachio.session_id ||
                      metadata.pistachio.sessionId,
                  ).slice(0, 10)}
                  ...
                </span>
              </span>
            )}
            {metadata.pistachio.trace_id && (
              <span>
                <span className="text-stone-400">trace:</span>{" "}
                <span
                  className="text-blue-400 hover:text-blue-300 underline decoration-dotted cursor-pointer"
                  onClick={() =>
                    navigate(`/admin/logs?trace=${metadata.pistachio.trace_id}`)
                  }
                >
                  {metadata.pistachio.trace_id}
                </span>
              </span>
            )}
          </div>
        </div>
      )}
      {metadata.provenance && (
        <div>
          <div className="text-[10px] uppercase tracking-widest text-amber-400 font-semibold mb-1">
            Provenance
          </div>
          <div className="flex flex-wrap gap-x-4 gap-y-1 text-[11px] font-mono">
            {metadata.provenance.action && (
              <span>
                <span className="text-stone-400">action:</span>{" "}
                <span className="text-stone-300">
                  {metadata.provenance.action}
                </span>
              </span>
            )}
            {metadata.provenance.id && (
              <span>
                <span className="text-stone-400">receipt:</span>{" "}
                <span className="text-stone-400">{metadata.provenance.id}</span>
              </span>
            )}
            {metadata.provenance.public_key && (
              <span>
                <span className="text-stone-400">signer:</span>{" "}
                <span className="text-cyan-400">
                  {String(metadata.provenance.public_key).slice(0, 20)}...
                </span>
              </span>
            )}
            {metadata.provenance.receipt_count != null && (
              <span>
                <span className="text-stone-400">receipts:</span>{" "}
                <span className="text-green-400">
                  {metadata.provenance.receipt_count}
                </span>
              </span>
            )}
            {metadata.provenance.merkle_root && (
              <span className="inline-flex items-center gap-1">
                <span className="text-stone-400">merkle:</span>
                <span className="text-cyan-400">
                  {String(metadata.provenance.merkle_root).slice(0, 16)}...
                </span>
                <button
                  className="text-stone-400 hover:text-stone-400"
                  title="Copy merkle root"
                  onClick={() =>
                    navigator.clipboard.writeText(
                      metadata.provenance.merkle_root,
                    )
                  }
                >
                  <svg
                    className="w-3 h-3"
                    fill="none"
                    stroke="currentColor"
                    viewBox="0 0 24 24"
                  >
                    <rect
                      x="9"
                      y="9"
                      width="13"
                      height="13"
                      rx="2"
                      ry="2"
                      strokeWidth="2"
                    />
                    <path
                      d="M5 15H4a2 2 0 01-2-2V4a2 2 0 012-2h9a2 2 0 012 2v1"
                      strokeWidth="2"
                    />
                  </svg>
                </button>
              </span>
            )}
            {metadata.provenance.service && (
              <span>
                <span className="text-stone-400">service:</span>{" "}
                <span className="text-stone-300">
                  {metadata.provenance.service}
                </span>
              </span>
            )}
          </div>
        </div>
      )}
      {metadata.provenance_aggregate && (
        <div>
          <div className="text-[10px] uppercase tracking-widest text-amber-400 font-semibold mb-1">
            Aggregate Receipt
          </div>
          <div className="flex flex-wrap gap-x-4 gap-y-1 text-[11px] font-mono">
            {metadata.provenance_aggregate.action && (
              <span>
                <span className="text-stone-400">action:</span>{" "}
                <span className="text-stone-300">
                  {metadata.provenance_aggregate.action}
                </span>
              </span>
            )}
            {metadata.provenance_aggregate.id && (
              <span>
                <span className="text-stone-400">receipt:</span>{" "}
                <span className="text-stone-400">
                  {metadata.provenance_aggregate.id}
                </span>
              </span>
            )}
            {metadata.provenance_aggregate.public_key && (
              <span>
                <span className="text-stone-400">signer:</span>{" "}
                <span className="text-cyan-400">
                  {String(metadata.provenance_aggregate.public_key).slice(
                    0,
                    20,
                  )}
                  ...
                </span>
              </span>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
