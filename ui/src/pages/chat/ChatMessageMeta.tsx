import type { ModelSpec } from "../../types";
import type { Message } from "./chatTypes";
import { ChatMessageRaw } from "./ChatMessageRaw";

const COPY_ICON_PATH =
  "M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z";

/** Web sources disclosure shown under an assistant message. */
export function ChatMessageSources({ sources }: { sources: Message["sources"] }) {
  if (!sources || sources.length === 0) return null;
  return (
    <details className="mt-2 pt-2 border-t border-white/10 group">
      <summary className="cursor-pointer select-none flex items-center gap-1.5 text-xs text-stone-400 hover:text-stone-300 transition-colors">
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
        <span className="font-medium">Sources ({sources.length})</span>
      </summary>
      <ol className="mt-2 space-y-1.5 text-xs list-decimal list-inside">
        {sources.map((src, i) => (
          <li key={i} className="text-stone-400">
            <a
              href={src.url}
              target="_blank"
              rel="noopener noreferrer"
              className="text-cyan-400 hover:text-cyan-300 hover:underline"
            >
              {src.title || src.url}
            </a>
            {src.snippet && (
              <p className="ml-5 text-stone-500 text-xs mt-0.5 line-clamp-2">
                {src.snippet}
              </p>
            )}
          </li>
        ))}
      </ol>
    </details>
  );
}

function CopyButton({ value, title }: { value: string; title: string }) {
  return (
    <button
      onClick={() => navigator.clipboard.writeText(value)}
      className="text-stone-500 hover:text-white flex-shrink-0"
      title={title}
    >
      <svg
        className="w-3.5 h-3.5"
        fill="none"
        stroke="currentColor"
        viewBox="0 0 24 24"
      >
        <path
          strokeLinecap="round"
          strokeLinejoin="round"
          strokeWidth={2}
          d={COPY_ICON_PATH}
        />
      </svg>
    </button>
  );
}

interface ChatMessageMetaProps {
  msg: Message;
  models: ModelSpec[];
  expandedDetails: Set<string>;
  setExpandedDetails: React.Dispatch<React.SetStateAction<Set<string>>>;
}

/** Metadata footer: model, stats, session/provider links, raw req/resp. */
export function ChatMessageMeta({
  msg,
  models,
  expandedDetails,
  setExpandedDetails,
}: ChatMessageMetaProps) {
  const show =
    (msg.latencyMs && !msg.isStreaming) ||
    (!msg.isStreaming &&
      msg.content.startsWith("**Error:") &&
      (msg.model || msg.rawRequest || msg.meta));
  if (!show) return null;

  return (
    <div className="mt-2 pt-2 border-t border-white/10 space-y-1.5">
      {/* Model name — prominent */}
      {msg.model && (
        <div className="text-sm font-semibold text-violet-400 mb-1">
          {models.find((m) => m.id === msg.model)?.displayName || msg.model}
        </div>
      )}
      {/* Stats bar */}
      <div className="flex items-center gap-2 text-xs flex-wrap">
        <span className="text-cyan-400 font-mono">{msg.latencyMs}ms</span>
        {msg.tokens && (
          <>
            <span className="text-stone-600">|</span>
            <span className="text-orange-400" title="Tokens sent (prompt)">
              ↑{msg.tokens.prompt}
            </span>
            <span
              className="text-green-400"
              title="Tokens received (completion)"
            >
              ↓{msg.tokens.completion}
            </span>
          </>
        )}
        {msg.meta?.stake && (
          <>
            <span className="text-stone-600">|</span>
            <span className="text-yellow-400 font-mono">
              {msg.meta.stake} MOR
            </span>
          </>
        )}
      </div>
      {/* Session & Provider links */}
      {msg.meta?.sessionId && (
        <div className="flex items-center gap-2 text-xs">
          <span className="text-stone-500 w-16 flex-shrink-0">Session</span>
          <a
            href={`https://basescan.org/address/0x6aBE1d282f72B474E54527D93b979A4f64d3030a#readContract#F${msg.meta.sessionId}`}
            target="_blank"
            rel="noopener noreferrer"
            className="text-yellow-400 hover:text-yellow-300 font-mono truncate max-w-[160px] sm:max-w-none block"
            title="View on BaseScan"
          >
            {msg.meta.sessionId}
          </a>
          <CopyButton value={msg.meta.sessionId} title="Copy session ID" />
        </div>
      )}
      {msg.meta?.provider && (
        <div className="flex items-center gap-2 text-xs">
          <span className="text-stone-500 w-16 flex-shrink-0">Provider</span>
          <a
            href={`https://basescan.org/address/${msg.meta.provider}`}
            target="_blank"
            rel="noopener noreferrer"
            className="text-purple-400 hover:text-purple-300 font-mono truncate max-w-[160px] sm:max-w-none block"
            title="View on BaseScan"
          >
            {msg.meta.provider}
          </a>
          <CopyButton
            value={msg.meta.provider}
            title="Copy provider address"
          />
        </div>
      )}
      {/* Raw Request/Response disclosure */}
      <ChatMessageRaw
        msg={msg}
        models={models}
        expandedDetails={expandedDetails}
        setExpandedDetails={setExpandedDetails}
      />
    </div>
  );
}
