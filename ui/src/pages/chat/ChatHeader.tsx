import { Button } from "../../components/Button";
import { PageHeader } from "../../components/PageHeader";
import { ChatIcon } from "../../components/nav/icons";

interface ContextPreview {
  messageCount: number;
  estimatedTokens: number;
  truncated: boolean;
  originalCount: number;
}

interface ChatHeaderProps {
  contextPreview: ContextPreview;
  payloadPct: number;
  summarizing: boolean;
  sessionTokens: { prompt: number; completion: number; total: number };
  showSettings: boolean;
  setShowSettings: (v: boolean) => void;
  hasMessages: boolean;
  onClear: () => void;
}

export function ChatHeader({
  contextPreview,
  payloadPct,
  summarizing,
  sessionTokens,
  showSettings,
  setShowSettings,
  hasMessages,
  onClear,
}: ChatHeaderProps) {
  return (
    <div className="mb-2 flex-shrink-0">
      <PageHeader icon={<ChatIcon />} title="Chat">
        <div className="flex items-center gap-2 sm:gap-4">
          <div className="hidden sm:flex text-xs bg-stone-800 px-3 py-1.5 rounded-lg border border-stone-700 items-center gap-3">
            <div
              className="flex items-center gap-1.5"
              title="Estimated tokens in current thread"
            >
              <span className="text-stone-500">Thread:</span>
              <span
                className={`font-medium ${payloadPct > 70 ? "text-amber-400" : "text-blue-400"}`}
              >
                ~{contextPreview.estimatedTokens.toLocaleString()}
              </span>
              {contextPreview.truncated && (
                <span
                  className="text-yellow-500"
                  title={`${contextPreview.originalCount - contextPreview.messageCount} older messages trimmed`}
                >
                  ({contextPreview.originalCount - contextPreview.messageCount}{" "}
                  trimmed)
                </span>
              )}
            </div>
            <span className="text-stone-600">|</span>
            <div
              className="flex items-center gap-1.5"
              title="Payload size relative to provider signing limit"
            >
              <span className="text-stone-500">Payload:</span>
              <span
                className={`font-medium ${payloadPct > 90 ? "text-red-400" : payloadPct > 70 ? "text-amber-400" : "text-green-400"}`}
              >
                {payloadPct}%
              </span>
            </div>
            {summarizing && (
              <>
                <span className="text-stone-600">|</span>
                <span
                  className="text-amber-300"
                  title="Summarizing older messages before sending"
                >
                  Summarizing...
                </span>
              </>
            )}
            {sessionTokens.total > 0 && (
              <>
                <span className="text-stone-600">|</span>
                <div
                  className="flex items-center gap-1.5"
                  title="Total tokens used this session"
                >
                  <span className="text-stone-500">Session:</span>
                  <span className="text-green-400 font-medium">
                    {sessionTokens.total.toLocaleString()}
                  </span>
                  <span className="text-stone-600">(</span>
                  <span
                    className="text-orange-400"
                    title="Tokens sent (prompts)"
                  >
                    &#8593;{sessionTokens.prompt.toLocaleString()}
                  </span>
                  <span
                    className="text-cyan-400"
                    title="Tokens received (completions)"
                  >
                    &#8595;{sessionTokens.completion.toLocaleString()}
                  </span>
                  <span className="text-stone-600">)</span>
                </div>
              </>
            )}
          </div>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => setShowSettings(!showSettings)}
          >
            &#9881;&#65039;
          </Button>
          {hasMessages && (
            <Button variant="ghost" size="sm" onClick={onClear}>
              Clear
            </Button>
          )}
        </div>
      </PageHeader>
    </div>
  );
}
