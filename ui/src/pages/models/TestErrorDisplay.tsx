import type { ModelSpec } from "../../types";

function parseNoLaneError(error: string): {
  type: "no_lane_staked" | "no_lane_available" | "other";
  message: string;
  suggestions: string[];
} {
  const lowerError = String(error || "").toLowerCase();

  if (
    lowerError.includes("no lanes configured") ||
    lowerError.includes("no_open_lane")
  ) {
    const tryMatch = error.match(/Try:\s*([0-9a-fx,\s]+)/i);
    const suggestions: string[] = [];
    if (tryMatch) {
      const hashList = tryMatch[1]
        .split(",")
        .map((h) => h.trim())
        .filter((h) => h.startsWith("0x"));
      suggestions.push(...hashList.slice(0, 5));
    }
    return {
      type: "no_lane_staked",
      message: "No session staked for this model",
      suggestions,
    };
  }

  if (
    lowerError.includes("all lanes busy") ||
    lowerError.includes("lane_busy")
  ) {
    return {
      type: "no_lane_available",
      message: "All lanes are currently in use. Try again shortly.",
      suggestions: [],
    };
  }

  return { type: "other", message: error, suggestions: [] };
}

function resolveModelHash(
  hash: string,
  models: ModelSpec[],
  pricingModel?: string,
): string {
  if (
    pricingModel &&
    !pricingModel.startsWith("0x") &&
    pricingModel.length < 60
  )
    return pricingModel;
  for (const model of models) {
    if (model.stakeId === hash) return model.displayName;
  }
  return `${hash.slice(0, 8)}...${hash.slice(-4)}`;
}

export { parseNoLaneError };

interface TestErrorDisplayProps {
  error: string;
  models: ModelSpec[];
  onTestModel: (model: ModelSpec) => void;
  onAutoStake?: (model: ModelSpec) => void;
  currentModel?: ModelSpec | null;
}

export function TestErrorDisplay({
  error,
  models,
  onTestModel,
  onAutoStake,
  currentModel,
}: TestErrorDisplayProps) {
  const parsed = parseNoLaneError(error);

  if (parsed.type === "no_lane_staked") {
    return (
      <div className="space-y-3">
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
            <p className="text-yellow-400 font-medium">{parsed.message}</p>
            <p className="text-stone-400 text-xs mt-1">
              You need to stake MOR for this model to use it.
            </p>
          </div>
        </div>

        {onAutoStake && currentModel && (
          <div className="pt-2 border-t border-stone-700">
            <button
              onClick={() => onAutoStake(currentModel)}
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
              Stake 1 Session for {currentModel.displayName}
            </button>
            <p className="text-stone-500 text-xs mt-2 text-center">
              Opens a session so you can test this model
            </p>
          </div>
        )}

        {parsed.suggestions.length > 0 && (
          <div className="pt-2 border-t border-stone-700">
            <p className="text-stone-500 text-xs mb-2">
              Or try models you already have staked:
            </p>
            <div className="flex flex-wrap gap-2">
              {parsed.suggestions.map((hash, idx) => {
                const displayName = resolveModelHash(hash, models);
                const matchedModel = models.find(
                  (m) => m.stakeId === hash || m.id === hash,
                );
                return (
                  <button
                    key={idx}
                    onClick={() => matchedModel && onTestModel(matchedModel)}
                    disabled={!matchedModel}
                    className={`px-2 py-1 text-xs rounded transition-colors ${matchedModel ? "bg-stone-700 text-green-400 hover:bg-stone-600 cursor-pointer" : "bg-stone-800 text-stone-500 cursor-not-allowed"}`}
                    title={hash}
                  >
                    {displayName}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>
    );
  }

  if (parsed.type === "no_lane_available") {
    return (
      <div className="flex items-start gap-2">
        <svg
          className="w-4 h-4 text-orange-400 mt-0.5 flex-shrink-0"
          fill="currentColor"
          viewBox="0 0 20 20"
        >
          <path
            fillRule="evenodd"
            d="M10 18a8 8 0 100-16 8 8 0 000 16zm1-12a1 1 0 10-2 0v4a1 1 0 00.293.707l2.828 2.829a1 1 0 101.415-1.415L11 9.586V6z"
            clipRule="evenodd"
          />
        </svg>
        <div>
          <p className="text-orange-400 font-medium">{parsed.message}</p>
          <p className="text-stone-400 text-xs mt-1">
            You have a session for this model, but all sessions are busy. Wait a
            moment and retry.
          </p>
        </div>
      </div>
    );
  }

  const truncatedError =
    error.length > 200 ? error.slice(0, 200) + "..." : error;
  return <p className="text-red-400 text-sm break-words">{truncatedError}</p>;
}
