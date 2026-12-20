import type { LogEntry } from "../../api/client";
import { HighlightedLogMessage } from "./logHighlight";
import {
  levelColors,
  levelBgColors,
  categoryStyles,
  CategoryIcon,
  formatTimestamp,
} from "./constants";

export function LogEntryRow({
  entry,
  expanded,
  onToggle,
  onTraceClick,
}: {
  entry: LogEntry;
  expanded: boolean;
  onToggle: () => void;
  onTraceClick?: (traceId: string) => void;
}) {
  const style = categoryStyles[entry.category] || {
    text: "text-stone-400",
    bg: "bg-transparent",
    border: "border-stone-500/50",
  };

  return (
    <div
      className={`border-b border-stone-800 transition-colors ${levelBgColors[entry.level]} hover:bg-stone-800/50`}
    >
      <div
        className="flex items-center gap-1.5 sm:gap-3 px-2 sm:px-4 py-2 cursor-pointer font-mono text-xs sm:text-sm"
        onClick={onToggle}
      >
        {/* Timestamp - hidden on mobile */}
        <span className="hidden sm:inline text-stone-500 text-xs w-24 flex-shrink-0">
          {formatTimestamp(entry.timestamp)}
        </span>

        {/* Level */}
        <span
          className={`w-10 sm:w-14 flex-shrink-0 uppercase text-[10px] sm:text-xs font-bold ${levelColors[entry.level]}`}
        >
          {entry.level}
        </span>

        {/* Category - icon only on mobile */}
        <span
          className={`px-1.5 sm:px-2 py-0.5 rounded text-xs border flex-shrink-0 flex items-center ${style.text} ${style.bg} ${style.border}`}
        >
          <CategoryIcon category={entry.category} />
          <span className="hidden sm:inline">{entry.category}</span>
        </span>

        {/* Message */}
        <span className="text-stone-200 flex-1 truncate">
          <HighlightedLogMessage text={entry.message} />
        </span>

        {/* Inference-specific chips: prompt/completion + short result preview.
            Backend emits prompt_tokens / completion_tokens / result_preview on
            the `Chat completed` event. Surface them inline so the Activity
            Log actually tells you what was said and how much was generated,
            not just "Chat completed: model". */}
        {(entry.category === "inference" || entry.category === "protocol") &&
          entry.data &&
          (() => {
            const d = entry.data as Record<string, unknown>;
            const prompt =
              typeof d.prompt_tokens === "number" ? d.prompt_tokens : undefined;
            const completion =
              typeof d.completion_tokens === "number"
                ? d.completion_tokens
                : undefined;
            const providerMs =
              typeof d.provider_ms === "number" ? d.provider_ms : undefined;
            const session =
              typeof d.session === "string" ? d.session : undefined;
            const provider =
              typeof d.provider === "string" ? d.provider : undefined;
            const error = typeof d.error === "string" ? d.error : undefined;
            const attempt =
              typeof d.attempt === "number" ? d.attempt : undefined;
            const finish =
              typeof d.finish_reason === "string" ? d.finish_reason : undefined;
            return (
              <span className="hidden sm:flex items-center gap-2 text-[11px] font-mono flex-shrink-0">
                {prompt !== undefined && (
                  <span className="text-orange-400" title="Prompt tokens">
                    ↑{prompt}
                  </span>
                )}
                {completion !== undefined && (
                  <span className="text-green-400" title="Completion tokens">
                    ↓{completion}
                  </span>
                )}
                {providerMs !== undefined && (
                  <span className="text-cyan-400" title="Provider latency">
                    {providerMs}ms
                  </span>
                )}
                {session && (
                  <span
                    className="text-stone-400"
                    title={`Session: ${session}`}
                  >
                    <span className="text-stone-600 text-[9px]">S:</span>
                    {session.slice(0, 8)}
                  </span>
                )}
                {provider && (
                  <span
                    className="text-stone-400"
                    title={`Provider: ${provider}`}
                  >
                    <span className="text-stone-600 text-[9px]">P:</span>
                    {provider.slice(0, 8)}
                  </span>
                )}
                {attempt !== undefined && attempt > 1 && (
                  <span className="text-amber-400" title="Retry attempt">
                    #{attempt}
                  </span>
                )}
                {finish && finish !== "stop" && (
                  <span className="text-amber-400 uppercase">{finish}</span>
                )}
                {error && (
                  <span
                    className="text-red-400 max-w-[16rem] truncate"
                    title={error}
                  >
                    {error.slice(0, 40)}
                  </span>
                )}
              </span>
            );
          })()}

        {/* Trace ID badge (clickable) */}
        {entry.trace_id && (
          <button
            onClick={(e) => {
              e.stopPropagation();
              onTraceClick?.(entry.trace_id!);
            }}
            className="px-1.5 py-0.5 bg-cyan-900/50 hover:bg-cyan-800/50 text-cyan-400 rounded text-[10px] font-mono transition-colors"
            title={`View trace: ${entry.trace_id}`}
          >
            {entry.trace_id.slice(0, 8)}...
          </button>
        )}

        {/* Duration (if present) */}
        {entry.duration_ms !== undefined && (
          <span className="hidden sm:inline text-stone-500 text-xs">
            {entry.duration_ms}ms
          </span>
        )}

        {/* Expand indicator */}
        <span className="text-stone-600 text-[10px]">
          {expanded ? "▼" : "▶"}
        </span>
      </div>

      {/* Expanded details */}
      {expanded && (
        <div className="px-4 py-3 bg-stone-800/60 border-t border-stone-700 border-l-2 border-l-blue-500/40 space-y-2">
          <div className="text-xs text-stone-200 whitespace-pre-wrap break-all font-mono">
            <HighlightedLogMessage text={entry.message} />
          </div>
          {entry.data && Object.keys(entry.data as Record<string, unknown>).length > 0 ? (
            <div className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs">
              {Object.entries(entry.data as Record<string, unknown>).map(
                ([k, v]) => (
                  <div key={k} className="contents">
                    <span className="text-stone-500 text-right">{k}</span>
                    <span
                      className={`font-mono break-all ${
                        k === "error"
                          ? "text-red-400"
                          : k.includes("token")
                            ? "text-green-400"
                            : k.includes("ms") || k === "duration_ms"
                              ? "text-cyan-400"
                              : k === "provider" || k === "session"
                                ? "text-stone-300"
                                : "text-stone-300"
                      }`}
                    >
                      {typeof v === "string" ? (
                        <HighlightedLogMessage text={v} />
                      ) : (
                        JSON.stringify(v)
                      )}
                    </span>
                  </div>
                ),
              )}
            </div>
          ) : (
            <div className="text-xs text-stone-500 italic">No additional data</div>
          )}
        </div>
      )}
    </div>
  );
}
