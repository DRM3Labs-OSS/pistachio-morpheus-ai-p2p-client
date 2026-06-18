import { Modal } from "../../components/Modal";
import type { ModelSpec } from "../../types";
import { CopyButton } from "./ModelIcons";
import { TestErrorDisplay } from "./TestErrorDisplay";
import { TEST_PROMPT } from "./probeConstants";

interface TestModalProps {
  testModel: ModelSpec | null;
  testResult: {
    loading: boolean;
    response?: string;
    error?: string;
    latency?: number;
  };
  models: ModelSpec[];
  onClose: () => void;
  onTestModel: (model: ModelSpec) => void;
  onAutoStake: (model: ModelSpec) => void;
}

export function TestModal({
  testModel,
  testResult,
  models,
  onClose,
  onTestModel,
  onAutoStake,
}: TestModalProps) {
  return (
    <Modal
      isOpen={testModel !== null}
      onClose={onClose}
      title={`Test: ${testModel?.displayName ?? ""}`}
      size="md"
    >
      <div className="space-y-4">
        <div>
          <label className="text-xs text-stone-500 uppercase tracking-wide">
            Prompt
          </label>
          <p className="text-stone-300 font-mono text-sm bg-stone-800 px-3 py-2 rounded mt-1">
            {TEST_PROMPT}
          </p>
        </div>
        <div>
          <label className="text-xs text-stone-500 uppercase tracking-wide">
            Response
          </label>
          <div className="bg-stone-800 px-3 py-2 rounded mt-1 min-h-[60px]">
            {testResult.loading ? (
              <div className="flex items-center gap-2 text-stone-400">
                <div className="flex gap-1">
                  {[0, 1, 2, 3].map((i) => (
                    <div
                      key={i}
                      className="w-1.5 h-4 bg-green-500 rounded-sm animate-pulse"
                      style={{ animationDelay: `${i * 0.1}s` }}
                    />
                  ))}
                </div>
                <span>Testing...</span>
              </div>
            ) : testResult.error ? (
              <TestErrorDisplay
                error={testResult.error}
                models={models}
                onTestModel={onTestModel}
                onAutoStake={onAutoStake}
                currentModel={testModel}
              />
            ) : (
              <p className="text-white font-mono text-sm">
                {testResult.response}
              </p>
            )}
          </div>
        </div>
        {testResult.latency && (
          <div className="flex gap-4 text-sm">
            <div>
              <span className="text-stone-500">Latency:</span>{" "}
              <span className="text-stone-300">{testResult.latency}ms</span>
            </div>
          </div>
        )}
        {!testResult.loading && (
          <div className="flex items-center justify-between pt-2 border-t border-stone-700">
            <div className="flex items-center gap-2">
              {testResult.error ? (
                <>
                  <span className="w-2 h-2 rounded-full bg-red-500" />
                  <span className="text-red-400 text-sm">Failed</span>
                </>
              ) : (
                <>
                  <span className="w-2 h-2 rounded-full bg-emerald-500" />
                  <span className="text-emerald-400 text-sm">Passed</span>
                </>
              )}
            </div>
            {testResult.error && <CopyButton text={testResult.error} />}
          </div>
        )}
      </div>
    </Modal>
  );
}
