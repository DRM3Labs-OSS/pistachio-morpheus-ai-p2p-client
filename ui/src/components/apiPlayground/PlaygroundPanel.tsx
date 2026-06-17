/** Request + response panel for the API Playground "Playground" sub-tab. */
import { MetadataPanel, type PlaygroundMetadata } from "./MetadataPanel";
import { syntaxHighlight } from "./highlight";
import type { Endpoint } from "./endpoints";

interface Props {
  selected: Endpoint;
  baseUrl: string;
  effectivePath: string;
  apiKey: string;
  isGateway: boolean;
  walletOverride: string;
  setWalletOverride: (v: string) => void;
  requestBody: string;
  setRequestBody: (v: string) => void;
  running: boolean;
  run: () => void;
  responseStatus: string;
  responseTime: string;
  responseSize: string;
  responseHeaders: string;
  responseBody: string;
  metadata: PlaygroundMetadata | null;
  isOk: boolean;
  isErr: string | boolean;
}

export function PlaygroundPanel({
  selected,
  baseUrl,
  effectivePath,
  apiKey,
  isGateway,
  walletOverride,
  setWalletOverride,
  requestBody,
  setRequestBody,
  running,
  run,
  responseStatus,
  responseTime,
  responseSize,
  responseHeaders,
  responseBody,
  metadata,
  isOk,
  isErr,
}: Props) {
  return (
    <div className="space-y-3">
      {/* Wallet Address */}
      <div className="flex items-center gap-2 text-xs">
        <span className="text-stone-400">Wallet:</span>
        <input
          type="text"
          value={walletOverride}
          onChange={(e) => setWalletOverride(e.target.value)}
          placeholder="0x..."
          className="flex-1 bg-stone-800/50 border border-stone-700/50 text-stone-300 font-mono text-xs px-2 py-1 outline-none focus:border-green-500/50"
        />
      </div>
      {/* Request */}
      <div className="border border-stone-700/50">
        <div className="flex items-center gap-2 px-3 py-2 border-b border-stone-700/50">
          <span
            className={`text-xs font-bold px-2 py-1 ${
              selected.method === "GET"
                ? "text-blue-400 bg-blue-500/10"
                : "text-pink-400 bg-pink-500/10"
            }`}
          >
            {selected.method}
          </span>
          <code className="text-green-400 text-xs font-mono flex-1 truncate">
            {baseUrl}
            {effectivePath}
          </code>
          <button
            onClick={run}
            disabled={running}
            className="px-4 py-1.5 bg-green-500 text-black text-xs font-bold hover:bg-green-400 disabled:opacity-40 transition-colors"
          >
            {running ? "RUNNING..." : "RUN"}
          </button>
        </div>
        {/* Headers */}
        <div className="px-3 py-2 text-[11px] font-mono border-b border-stone-700/30 space-y-0.5">
          <div>
            <span className="text-blue-400">Accept</span>
            <span className="text-stone-400">:</span>{" "}
            <span className="text-stone-400">application/json</span>
          </div>
          {selected.auth && apiKey && isGateway && (
            <div>
              <span className="text-amber-400">Authorization</span>
              <span className="text-stone-400">:</span>{" "}
              <span className="text-amber-300">
                Bearer {apiKey.slice(0, 12)}...
              </span>
            </div>
          )}
          {selected.method === "POST" && (
            <div>
              <span className="text-blue-400">Content-Type</span>
              <span className="text-stone-400">:</span>{" "}
              <span className="text-stone-400">application/json</span>
            </div>
          )}
        </div>
        {/* Body (POST only) */}
        {selected.method === "POST" && (
          <textarea
            value={requestBody}
            onChange={(e) => setRequestBody(e.target.value)}
            className="w-full bg-stone-900 text-stone-300 text-xs font-mono p-3 outline-none resize-y min-h-[120px] border-none"
            spellCheck={false}
          />
        )}
      </div>

      {/* Response */}
      <div className="border border-stone-700/50">
        <div className="flex items-center justify-between px-3 py-2 bg-stone-800/50 border-b border-stone-700/50">
          <span className="text-[10px] uppercase tracking-widest text-stone-400 font-semibold">
            Response
          </span>
          <div className="flex gap-3 text-xs">
            {responseStatus && (
              <span
                className={
                  isOk
                    ? "text-green-400 font-bold"
                    : isErr
                      ? "text-red-400 font-bold"
                      : "text-stone-400"
                }
              >
                {responseStatus}
              </span>
            )}
            {responseTime && (
              <span className="text-pink-400">{responseTime}</span>
            )}
            {responseSize && (
              <span className="text-purple-400">{responseSize}</span>
            )}
          </div>
        </div>
        {/* Response Headers */}
        {responseHeaders && (
          <div className="px-3 py-2 text-[11px] font-mono border-b border-stone-700/30 max-h-24 overflow-y-auto space-y-0.5">
            {responseHeaders.split("\n").map((h, i) => {
              const colonIdx = h.indexOf(":");
              if (colonIdx === -1)
                return (
                  <div key={i} className="text-stone-400">
                    {h}
                  </div>
                );
              return (
                <div key={i}>
                  <span className="text-blue-400">{h.slice(0, colonIdx)}</span>
                  <span className="text-stone-400">:</span>
                  <span className="text-stone-400">{h.slice(colonIdx + 1)}</span>
                </div>
              );
            })}
          </div>
        )}
        {/* Metadata Panel — provider metrics, provenance */}
        {metadata && <MetadataPanel metadata={metadata} />}
        {/* Response Body */}
        <pre
          className="px-3 py-3 text-xs font-mono overflow-auto max-h-[400px] text-stone-300"
          dangerouslySetInnerHTML={{
            __html: responseBody
              ? syntaxHighlight(responseBody)
              : '<span class="text-stone-400">Select an endpoint and press RUN</span>',
          }}
        />
      </div>
    </div>
  );
}
