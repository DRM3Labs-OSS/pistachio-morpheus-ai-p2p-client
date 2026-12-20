interface Feedback {
  type: "success" | "error" | "info";
  message: string;
  cliCommand?: string;
  sessionId?: string;
  txHash?: string;
}

interface FeedbackToastProps {
  feedback: Feedback;
  onDismiss: () => void;
}

export type { Feedback };

export function FeedbackToast({ feedback, onDismiss }: FeedbackToastProps) {
  return (
    <div
      className={`px-4 py-3 flex items-start gap-3 ${
        feedback.type === "info"
          ? "bg-black border border-green-500/30"
          : feedback.type === "success"
            ? "bg-green-500/15 border border-green-500/50"
            : "bg-red-500/15 border border-red-500/50"
      }`}
    >
      {feedback.type === "info" ? (
        <div className="flex items-center gap-2 text-green-400 font-mono text-sm flex-1">
          <span className="text-green-600">$</span>
          <span>{feedback.message}</span>
          <span className="inline-block w-2 h-4 bg-green-400 animate-pulse" />
        </div>
      ) : (
        <>
          <div
            className={`w-6 h-6 rounded-full flex items-center justify-center flex-shrink-0 ${
              feedback.type === "success" ? "bg-green-500" : "bg-red-500"
            }`}
          >
            <svg
              className="w-4 h-4 text-white"
              fill="currentColor"
              viewBox="0 0 20 20"
            >
              {feedback.type === "success" ? (
                <path
                  fillRule="evenodd"
                  d="M16.707 5.293a1 1 0 010 1.414l-8 8a1 1 0 01-1.414 0l-4-4a1 1 0 011.414-1.414L8 12.586l7.293-7.293a1 1 0 011.414 0z"
                  clipRule="evenodd"
                />
              ) : (
                <path
                  fillRule="evenodd"
                  d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"
                  clipRule="evenodd"
                />
              )}
            </svg>
          </div>
          <div className="flex-1 min-w-0">
            <div
              className={`font-medium text-sm ${feedback.type === "success" ? "text-green-400" : "text-red-400"}`}
            >
              {(() => {
                try {
                  const p = JSON.parse(feedback.message);
                  return p.error || p.message || feedback.message;
                } catch {
                  return feedback.message;
                }
              })()}
            </div>
            {feedback.txHash && (
              <a
                href={`https://basescan.org/tx/${feedback.txHash}`}
                target="_blank"
                rel="noopener noreferrer"
                className="text-blue-400 hover:text-blue-300 text-xs font-mono mt-1 inline-block"
              >
                TX: {feedback.txHash.slice(0, 10)}...{feedback.txHash.slice(-8)}{" "}
                →
              </a>
            )}
            {feedback.cliCommand && (
              <div className="flex items-center gap-2 mt-1 px-2 py-1 bg-stone-900 rounded font-mono text-xs text-stone-300">
                <code className="flex-1">{feedback.cliCommand}</code>
                <button
                  onClick={() =>
                    navigator.clipboard.writeText(feedback.cliCommand!)
                  }
                  className="text-blue-400 hover:text-blue-300"
                >
                  copy
                </button>
              </div>
            )}
          </div>
        </>
      )}
      <button
        onClick={onDismiss}
        className="text-stone-500 hover:text-white flex-shrink-0"
      >
        <svg className="w-4 h-4" fill="currentColor" viewBox="0 0 20 20">
          <path
            fillRule="evenodd"
            d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"
            clipRule="evenodd"
          />
        </svg>
      </button>
    </div>
  );
}
