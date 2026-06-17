import { Modal } from "../../components/Modal";
import { useDataStore } from "../../stores/dataStore";
import type { ModelSpec } from "../../types";
import { parseNoLaneError } from "./TestErrorDisplay";
import { CONTEXT_PROBE_SIZES } from "./probeConstants";

interface ContextProbeModalProps {
  models: ModelSpec[];
  onAutoStake: (model: ModelSpec) => void;
}

export function ContextProbeModal({
  models,
  onAutoStake,
}: ContextProbeModalProps) {
  const contextProbe = useDataStore((s) => s.contextProbe);
  const setContextProbe = useDataStore((s) => s.setContextProbe);

  return (
    <Modal
      isOpen={contextProbe.running || contextProbe.results.length > 0}
      onClose={() =>
        setContextProbe({
          running: false,
          modelId: null,
          currentSize: 0,
          results: [],
          maxVerified: 0,
        })
      }
      title={`Context Probe: ${models.find((m) => m.id === contextProbe.modelId)?.displayName ?? ""}`}
      size="md"
    >
      <div className="space-y-4">
        <div>
          <label className="text-xs text-stone-500 uppercase tracking-wide">
            Testing context sizes
          </label>
          <p className="text-stone-400 text-sm mt-1">
            Sending progressively larger prompts to verify actual context window
            support.
          </p>
        </div>
        <div className="space-y-2">
          {CONTEXT_PROBE_SIZES.filter((s) => {
            const model = models.find((m) => m.id === contextProbe.modelId);
            return model ? s <= model.contextWindow : true;
          }).map((size) => {
            const result = contextProbe.results.find((r) => r.size === size);
            const isCurrent =
              contextProbe.running && contextProbe.currentSize === size;
            const isPending = !result && !isCurrent && contextProbe.running;
            return (
              <div key={size} className="flex items-center gap-3">
                <span className="text-stone-500 text-sm w-16">
                  {(size / 1000).toFixed(0)}K
                </span>
                <div className="flex-1 h-2 bg-stone-800 rounded overflow-hidden">
                  {result?.passed && (
                    <div className="h-full bg-green-500 w-full" />
                  )}
                  {result && !result.passed && (
                    <div className="h-full bg-red-500 w-full" />
                  )}
                  {isCurrent && (
                    <div className="h-full bg-yellow-500 w-1/2 animate-pulse" />
                  )}
                </div>
                <span className="text-xs w-20 text-right">
                  {result?.passed && (
                    <span className="text-green-400">{result.latencyMs}ms</span>
                  )}
                  {result && !result.passed && (
                    <span className="text-red-400">failed</span>
                  )}
                  {isCurrent && (
                    <span className="text-yellow-400">testing...</span>
                  )}
                  {isPending && <span className="text-stone-600">pending</span>}
                </span>
              </div>
            );
          })}
        </div>
        {!contextProbe.running && contextProbe.results.length > 0 && (
          <div className="pt-4 border-t border-stone-700 space-y-3">
            <div className="flex items-center gap-2">
              {contextProbe.maxVerified > 0 ? (
                <>
                  <span className="w-2 h-2 rounded-full bg-green-500" />
                  <span className="text-green-400">
                    Verified: {(contextProbe.maxVerified / 1000).toFixed(0)}K
                    context
                  </span>
                </>
              ) : (
                <>
                  <span className="w-2 h-2 rounded-full bg-red-500" />
                  <span className="text-red-400">All sizes failed</span>
                </>
              )}
            </div>
            {contextProbe.results.find((r) => !r.passed) &&
              (() => {
                const failedResult = contextProbe.results.find(
                  (r) => !r.passed,
                );
                const errorStr = failedResult?.error || "";
                const parsed = parseNoLaneError(errorStr);
                const probedModel = models.find(
                  (m) => m.id === contextProbe.modelId,
                );
                if (parsed.type === "no_lane_staked") {
                  return (
                    <div className="space-y-3 pt-2">
                      <div className="flex items-start gap-2">
                        <svg
                          className="w-4 h-4 text-yellow-400 mt-0.5 flex-shrink-0"
                          fill="currentColor"
                          viewBox="0 0 20 20"
                        >
                          <path
                            fillRule="evenodd"
                            d="M8.257 3.099c.765-1.36 2.722-1.36 3.486 0l5.58 9.92c.75 1.334-.213 2.98-1.742 2.98H4.42c-1.53 0-2.493-1.646-1.743-2.98l5.58-9.92zM11 13a1 1 0 11-2 0 1 1 0 012 0zm-1-8a1 1 0 00-1 1v3a1 1 0 002 0V6a1 1 0 00-1-1z"
                            clipRule="evenodd"
                          />
                        </svg>
                        <div className="flex-1">
                          <p className="text-yellow-400 font-medium">
                            {parsed.message}
                          </p>
                          <p className="text-stone-400 text-xs mt-1">
                            You need to stake MOR for this model to probe its
                            context.
                          </p>
                        </div>
                      </div>
                      {probedModel && (
                        <button
                          onClick={() => onAutoStake(probedModel)}
                          className="w-full flex items-center justify-center gap-2 px-3 py-2 bg-green-600 hover:bg-green-500 text-white font-medium rounded-lg transition-colors"
                        >
                          <svg
                            className="w-4 h-4"
                            fill="none"
                            stroke="currentColor"
                            viewBox="0 0 24 24"
                          >
                            <path
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              strokeWidth={2}
                              d="M12 6v6m0 0v6m0-6h6m-6 0H6"
                            />
                          </svg>
                          Stake 1 Session for {probedModel.displayName}
                        </button>
                      )}
                    </div>
                  );
                }
                return (
                  <p className="text-stone-500 text-xs mt-2">
                    Error:{" "}
                    {errorStr.length > 200
                      ? errorStr.slice(0, 200) + "..."
                      : errorStr}
                  </p>
                );
              })()}
            <button
              onClick={() => {
                const model = models.find((m) => m.id === contextProbe.modelId);
                const data = {
                  modelId: contextProbe.modelId,
                  displayName: model?.displayName,
                  reportedContext: model?.contextWindow,
                  testedContext: contextProbe.maxVerified,
                  date: new Date().toISOString(),
                  results: contextProbe.results.map((r) => ({
                    size: r.size,
                    sizeK: `${(r.size / 1000).toFixed(0)}K`,
                    passed: r.passed,
                    latencyMs: r.latencyMs,
                    error: r.error,
                  })),
                };
                navigator.clipboard.writeText(JSON.stringify(data, null, 2));
              }}
              className="w-full py-2 px-3 bg-stone-800 hover:bg-stone-700 text-stone-300 text-sm rounded transition-colors flex items-center justify-center gap-2"
            >
              <svg
                className="w-4 h-4"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth={2}
                  d="M8 5H6a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2v-1M8 5a2 2 0 002 2h2a2 2 0 002-2M8 5a2 2 0 012-2h2a2 2 0 012 2m0 0h2a2 2 0 012 2v3m2 4H10m0 0l3-3m-3 3l3 3"
                />
              </svg>
              Copy Results to Clipboard
            </button>
          </div>
        )}
      </div>
    </Modal>
  );
}
