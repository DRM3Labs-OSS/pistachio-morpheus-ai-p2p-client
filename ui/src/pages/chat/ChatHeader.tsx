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
          <div className="hidden sm:flex text-xs bg-stone-900/90 px-3 py-1.5 rounded-md border border-stone-700/60 items-center gap-3 font-mono tabular-nums">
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
            aria-label="Chat settings"
            title="Chat settings"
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
                strokeWidth={1.75}
                d="M9.594 3.94c.09-.542.56-.94 1.11-.94h2.593c.55 0 1.02.398 1.11.94l.213 1.281c.063.374.313.686.645.87.074.04.147.083.22.127.325.196.72.257 1.075.124l1.217-.456a1.125 1.125 0 011.37.49l1.296 2.247a1.125 1.125 0 01-.26 1.431l-1.003.827c-.293.241-.438.613-.43.992a7.723 7.723 0 010 .255c-.008.378.137.75.43.991l1.004.827c.424.35.534.955.26 1.43l-1.298 2.247a1.125 1.125 0 01-1.369.491l-1.217-.456c-.355-.133-.75-.072-1.076.124a6.47 6.47 0 01-.22.128c-.331.183-.581.495-.644.869l-.213 1.281c-.09.543-.56.941-1.11.941h-2.594c-.55 0-1.019-.398-1.11-.94l-.213-1.281c-.062-.374-.312-.686-.644-.87a6.52 6.52 0 01-.22-.127c-.325-.196-.72-.257-1.076-.124l-1.217.456a1.125 1.125 0 01-1.369-.49l-1.297-2.247a1.125 1.125 0 01.26-1.431l1.004-.827c.292-.24.437-.613.43-.991a6.932 6.932 0 010-.255c.007-.38-.138-.751-.43-.992l-1.004-.827a1.125 1.125 0 01-.26-1.43l1.297-2.247a1.125 1.125 0 011.37-.491l1.216.456c.356.133.751.072 1.076-.124.072-.044.146-.087.22-.128.332-.183.582-.495.644-.869l.214-1.28z"
              />
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={1.75}
                d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
              />
            </svg>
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
