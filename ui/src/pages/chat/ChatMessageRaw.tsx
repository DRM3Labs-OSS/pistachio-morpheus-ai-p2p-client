import type { ModelSpec } from "../../types";
import type { Message } from "./chatTypes";
import { SyntaxHighlightedJson } from "./ChatMessageParts";

interface ChatMessageRawProps {
  msg: Message;
  models: ModelSpec[];
  expandedDetails: Set<string>;
  setExpandedDetails: React.Dispatch<React.SetStateAction<Set<string>>>;
}

/** Raw request/response disclosure with Request/Response tabs + copy-debug. */
export function ChatMessageRaw({
  msg,
  models,
  expandedDetails,
  setExpandedDetails,
}: ChatMessageRawProps) {
  if (!(msg.rawRequest || msg.rawResponse)) return null;

  const showResponse =
    expandedDetails.has(msg.id) && !expandedDetails.has(`${msg.id}-req`);

  return (
    <details className="group mt-1">
      <summary className="cursor-pointer select-none flex items-center gap-1.5 text-xs text-stone-500 hover:text-stone-300 transition-colors">
        <svg
          className="w-3 h-3 transition-transform group-open:rotate-90"
          fill="none"
          stroke="currentColor"
          strokeWidth={2}
          viewBox="0 0 24 24"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            d="M9 5l7 7-7 7"
          />
        </svg>
        <span className="font-medium">Raw Request / Response</span>
        <button
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            const debug = {
              content: msg.content,
              model: msg.model,
              modelDisplay: models.find((m) => m.id === msg.model)?.displayName,
              latencyMs: msg.latencyMs,
              tokens: msg.tokens,
              meta: msg.meta,
              rawRequest: msg.rawRequest,
              rawResponse: msg.rawResponse,
              capturedAt: new Date().toISOString(),
            };
            navigator.clipboard
              .writeText(JSON.stringify(debug, null, 2))
              .then(() => {
                const btn = document.activeElement as HTMLButtonElement;
                if (btn) {
                  const orig = btn.textContent;
                  btn.textContent = "Copied";
                  setTimeout(() => {
                    btn.textContent = orig;
                  }, 2000);
                }
              });
          }}
          className="ml-auto px-2 py-0.5 rounded text-[10px] bg-stone-800 hover:bg-stone-700 border border-stone-700 text-stone-300 hover:text-white transition-colors"
          title="Copy full debug JSON to clipboard (model, session, provider, request, response, meta)"
        >
          Copy debug JSON
        </button>
      </summary>
      <div className="mt-2 space-y-2">
        {/* Tab bar */}
        <div className="flex gap-1">
          {!!msg.rawRequest && (
            <button
              onClick={() =>
                setExpandedDetails((prev) => {
                  const next = new Set(prev);
                  next.add(msg.id);
                  next.add(`${msg.id}-req`);
                  return next;
                })
              }
              className={`px-3 py-1 rounded-t text-xs font-medium transition-colors ${
                expandedDetails.has(`${msg.id}-req`) ||
                !expandedDetails.has(msg.id)
                  ? "bg-stone-800 text-green-400 border border-b-0 border-stone-600"
                  : "text-stone-500 hover:text-stone-300"
              }`}
            >
              Request
            </button>
          )}
          {!!msg.rawResponse && (
            <button
              onClick={() =>
                setExpandedDetails((prev) => {
                  const next = new Set(prev);
                  next.add(msg.id);
                  next.delete(`${msg.id}-req`);
                  return next;
                })
              }
              className={`px-3 py-1 rounded-t text-xs font-medium transition-colors ${
                showResponse
                  ? "bg-stone-800 text-cyan-400 border border-b-0 border-stone-600"
                  : "text-stone-500 hover:text-stone-300"
              }`}
            >
              Response
            </button>
          )}
        </div>
        {/* JSON panel */}
        <pre className="bg-stone-900/80 p-3 overflow-x-auto rounded-b rounded-tr border border-stone-700 text-xs max-h-80 overflow-y-auto">
          <SyntaxHighlightedJson
            data={showResponse ? msg.rawResponse : msg.rawRequest}
          />
        </pre>
      </div>
    </details>
  );
}
